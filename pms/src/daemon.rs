//! `pms daemon`: keep the taskbar looking the way `pms.toml` says, for as long as it
//! runs. Its loop wakes for meters, toasts and microphone changes, and:
//!
//!   1. once a second, asks the TAP for `status`. No TAP (explorer restarted, first run) -> inject
//!      one, once the taskbar's XAML island exists. A TAP of another build (from before an update)
//!      -> swap ours in (up to MAX_SWAPS times). A TAP copy or taskbar tree it hasn't configured
//!      yet, or one that drifted (someone ran `reset`) -> `reset` and apply the whole config again.
//!   2. shows or hides the hot-mic alert,
//!   3. samples the perf counters that are due and pushes the meters.
//!
//! The config file is reloaded when it changes. `pms daemon stop` (or Ctrl+C, or the tray
//! icon's Exit) restores the stock taskbar and exits; the TAP stays loaded, inert until the next
//! daemon. Paused (from the tray), or benched by the watchdog (watchdog.rs: explorer crashing,
//! or hooking it failing), the daemon keeps to itself: stock taskbar, native notifications.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows_core::{BOOL, HSTRING, PCWSTR, w};

use crate::config::{self, Config};
use crate::hotmic::{self, MicWatch};
use crate::meters::Sampler;
use crate::notices::{self, Notice, Notices, Sample};
use crate::system;
use crate::toasts::{self, Banners, Heard, Incoming, Listening};
use crate::tray::{self, Tray};
use crate::watchdog::{Kind, Watchdog};
use crate::lang::daemon as says;
use crate::{inject, log, send, taskbar_pid, update};

pub(crate) const STOP_EVENT: PCWSTR = w!(r"Local\PimpMyShellDaemonStop");
pub(crate) const INSTANCE_MUTEX: PCWSTR = w!(r"Local\PimpMyShellDaemon");
/// Consecutive failed exchanges with a TAP whose pipe exists before we replace it.
const MAX_FAILURES: u32 = 3;
const INJECT_BACKOFF: Duration = Duration::from_secs(5);
const APPLY_BACKOFF: Duration = Duration::from_secs(5);
const STATUS_EVERY: Duration = Duration::from_secs(1);
/// How long a window has to cover the taskbar before what's drawn on it rests: Alt+Tab through a full-screen window changes nothing.
const COVERED_AFTER: Duration = Duration::from_secs(2);
/// How often the mic loudness is read while the mic is hot.
const LEVEL_EVERY: Duration = Duration::from_millis(66);
/// How long an app that let go of the mic stays in the label.
const CLOSED_FOR: Duration = Duration::from_secs(10);
const TOAST_POLL: Duration = Duration::from_millis(500);
/// How long an app's next card waits after its last: what else comes from it meanwhile waits as one card, which says how many
/// more it stands for. A flood (a chat app opened after weeks: a thousand at a time) is then a card every few seconds, not a
/// thousand cards, each built, animated in and out, and restacking the deck.
const APP_GAP: Duration = Duration::from_secs(3);
/// How long the next card, from any app, waits after the last one came.
const CARD_GAP: Duration = Duration::from_millis(400);

/// How long to the next look at the notification center, holding `held`: asking for them costs Windows' notification service
/// more the more there are (tens of ms of its time for a few hundred), and it's the service that's delivering them.
fn toast_poll(held: usize) -> Duration {
    (TOAST_POLL + Duration::from_millis(2 * held.saturating_sub(200) as u64)).min(Duration::from_secs(3))
}
/// A card's time once it comes forward again with more behind it.
const QUEUED_TOAST_MS: u32 = 4000;
/// The most cards on screen at once (newest in front); older ones are let go (they stay in the notification center).
const DECK_MAX: usize = 8;
/// How long clicks on a card that has left are still taken (one may be in the TAP's queue as it goes).
const LATE_CLICKS: Duration = Duration::from_secs(2);
/// Windows' own "long" toast duration.
const LONG_TOAST_MS: u32 = 25_000;
/// How often to ask the TAP for clicks while a toast is up.
const EVENT_POLL: Duration = Duration::from_millis(120);
/// How often to look for apps installed since (their banners go off ahead of their first toast).
const NOTIFIER_SCAN: Duration = Duration::from_secs(600);
/// How often to try listening for notifications again, while Windows won't let us (notification access off): soon
/// after it's turned on, toasts come to the taskbar.
const LISTEN_RETRY: Duration = Duration::from_secs(15);
/// How long a config that didn't load waits before its notice shows: a save that writes the file in two goes
/// (truncated, then filled) loads at the second, and the notice never comes.
const CONFIG_NOTICE_AFTER: Duration = Duration::from_secs(3);
/// How often to work out whether Explorer could do with a restart.
const EXPLORER_LOOK_EVERY: Duration = Duration::from_secs(10 * 60);
/// How long a shell can go without its XAML taskbar before we say why we can't help: with software that can replace
/// it, and without (where it might just be a slow start, so longer).
const REPLACED_AFTER: Duration = Duration::from_secs(30);
const NO_TASKBAR_AFTER: Duration = Duration::from_secs(120);
/// How often to look for a bar of someone else's over a hidden taskbar.
const SHELL_CHECK: Duration = Duration::from_secs(60);
/// How many toasts in a row the taskbar may refuse before they all go back to Windows: one is a glitch, or one app's odd
/// toast, and not reason enough to give up on the taskbar.
const REFUSALS_ALLOWED: u32 = 2;
/// How long they stay with Windows before we try the taskbar again, doubling while it goes on refusing.
const REFUSED_RETRY: Duration = Duration::from_secs(5 * 60);
const REFUSED_RETRY_MAX: Duration = Duration::from_secs(60 * 60);
/// That the welcome has been offered, here. Nobody should sit through it twice.
const WELCOMED: &str = "welcomed.txt";
/// Which news has been shown: the welcome's pages on what's new, for somebody who's been here before. NEWS goes up by one each
/// time there's something worth showing them, and pms-gui's --whats-new says what it is.
const NEWS_SEEN: &str = "news.txt";
/// 1: the TVs, the PIMPBOX and Twatch TV (0.1.5). 2: ROCK, the PIMPBOX's second game (0.1.11).
const NEWS: u32 = 2;

/// Which news has been shown here (`NEWS_SEEN`): 0 for none. What's new shows what's come since.
pub fn news_seen() -> u32 {
    std::fs::read_to_string(pms_tap::data_dir().join(NEWS_SEEN)).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}
/// How many times in a row the meters may fail before we ask for a report.
const METER_FAILURES: u32 = 3;
/// Whose replaced taskbar we've explained: once is plenty, not at every sign-in.
const TOLD: &str = "taskbar-told.txt";

static STOP: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

extern "system" fn on_ctrl(_: u32) -> BOOL {
    unsafe { SetEvent(HANDLE(STOP.load(Ordering::Acquire))) }.is_ok().into()
}

/// Whether a daemon is running (it holds the single-instance mutex).
/// The daemon is ending to be started again (the supervisor does it, for the code pmsd ends with then): it was holding far
/// more memory than it should (leaks.rs), or a new version's ready and nobody would notice (switching.rs). Or it's on trial, and isn't
/// working here. What pmsd ends with says which (supervisor.rs's codes); 0, it's only ending.
pub static ENDS_WITH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn running() -> bool {
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, INSTANCE_MUTEX) } {
        Ok(h) => {
            unsafe { CloseHandle(h) }.ok();
            true
        }
        Err(_) => false,
    }
}

/// Signal a running daemon to restore the taskbar and exit.
pub fn stop() -> Result<String, String> {
    let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, STOP_EVENT) }.map_err(|_| "no daemon running".to_string())?;
    let r = unsafe { SetEvent(ev) }.map_err(|e| e.to_string());
    unsafe { CloseHandle(ev) }.ok();
    r.map(|()| "asked the daemon to stop".into())
}

/// How a daemon that was asked to stop did.
#[derive(Debug, PartialEq)]
pub enum Stopped {
    Itself,
    /// It wasn't answering, so it was ended, and what it would have put back was put back from here.
    Ended,
}

/// How long a daemon that's well takes to stop, about: after that, `slow` is told.
const STOPS_IN: Duration = Duration::from_secs(8);
/// And how much longer one that isn't answering has before it's ended.
pub const ENDED_IN: Duration = crate::stuck::GONE_IN.saturating_sub(STOPS_IN);

/// Asks a running daemon to stop, and sees to it that it does. One that's stuck ends itself (stuck.rs); one that can't even do that, or
/// is of a version that didn't, is ended from here. For a thread that may wait: `stuck::GONE_IN`, and a little, at the longest.
/// `slow`: called once, if it takes longer than it should.
pub fn stop_for_good(slow: impl FnOnce()) -> Result<Stopped, String> {
    // Which process it is, before it's asked: once it's gone, its number may be another's.
    let worker = worker();
    stop()?;
    let gone = |within: Duration| match &worker {
        Some((_, process)) => (unsafe { WaitForSingleObject(**process, within.as_millis() as u32) }) == WAIT_OBJECT_0,
        None => {
            let began = Instant::now();
            while running() && began.elapsed() < within {
                std::thread::sleep(Duration::from_millis(100));
            }
            !running()
        }
    };
    if gone(STOPS_IN) {
        return Ok(Stopped::Itself);
    }
    slow();
    if gone(ENDED_IN) {
        return Ok(Stopped::Itself);
    }
    let Some((pid, process)) = &worker else { return Err("it isn't stopping, and which process it is isn't known".into()) };
    // As Task Manager would: the supervisor takes that for what it is, and ends too.
    unsafe { TerminateProcess(**process, 1) }.map_err(|e| format!("it isn't stopping, and it can't be ended: {e}"))?;
    if !gone(Duration::from_secs(5)) {
        return Err("it's been ended, and it's still there: something in Windows is holding on to it".into());
    }
    crate::lastrun::ended_for_you(*pid);
    crate::stuck::put_back();
    Ok(Stopped::Ended)
}

/// The daemon that's running, and its process, to be waited for and ended: the one its marker names, if that's one of ours by its
/// program's name, and was there when the run began.
fn worker() -> Option<(u32, windows_core::Owned<HANDLE>)> {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};
    if !running() {
        return None;
    }
    let (pid, began) = crate::lastrun::who()?;
    let process = unsafe { windows_core::Owned::new(OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid).ok()?) };
    // Looked at with its handle held: its number can't be given to another meanwhile.
    crate::procs::ours().into_iter().find(|p| p.pid == pid && is_the_worker(&p.name, p.started, began))?;
    Some((pid, process))
}

/// Whether a process called `name`, started at `started` (100 ns since 1601), can be the daemon whose run began at `began` (unix seconds).
fn is_the_worker(name: &str, started: u64, began: u64) -> bool {
    let started = (started / 10_000_000).saturating_sub(11_644_473_600);
    (name.starts_with("pmsd.exe") || name.starts_with("pms.exe")) && started <= began + 2
}

/// The event that asks a running daemon for the sample card `kind`: an event says nothing but that it's set, so there's one for
/// each kind.
fn sample_event(kind: Sample) -> HSTRING {
    HSTRING::from(format!(r"Local\PimpMyShellSampleCard-{}", kind.name()))
}

/// The event the TAP sets when the pointer has rested on a meter, or left it (tops.rs): the daemon then asks it what's looked at.
const LOOKING_EVENT: PCWSTR = w!(r"Local\PimpMyShellLooking");

/// Ask a running daemon for a sample card of `kind` in the taskbar, now (the settings' Test buttons, `pms card`). The daemon
/// shows it as it does any card, so its deck knows of it: sent to the TAP from here it'd stay up for good, with nothing to take
/// it down.
pub fn sample_card(kind: Sample) -> Result<String, String> {
    let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &sample_event(kind)) }
        .map_err(|_| if running() { "the daemon that's running shows no sample cards (an older one?)".to_string() } else { "no daemon running".to_string() })?;
    let r = unsafe { SetEvent(ev) }.map_err(|e| e.to_string());
    unsafe { CloseHandle(ev) }.ok();
    r.map(|()| format!("asked the daemon for a sample card: {}", kind.name()))
}

/// A minute of peace and quiet, from the shopping channel (shop/).
#[derive(Clone, Copy)]
enum Peace {
    /// Bought then: it's said to be first.
    Bought(Instant),
    /// Here since then.
    Here(Instant),
}

/// How long it's said to be sold before there is any, and how long it lasts.
const SOLD_FOR: Duration = Duration::from_secs(2);
const PEACE_FOR: Duration = Duration::from_secs(60);

struct Daemon {
    /// What's on the `screen` meter: a TV, or a game. Drawn in the studio (pms-studio.exe), or here as `PMS_STUDIO=0` says.
    tvs: crate::studio::Tvs,
    /// The Media Pimpers in windows of their own.
    pimpers: crate::pimper::Windows,
    /// Twatch's sets, which stay here, with what they fetch; and how busy the PC is, which their players go by.
    twatch: crate::twatch::Group,
    load: crate::load::Load,
    path: PathBuf,
    /// The strip the TAP has, as the commands that made it.
    strip: Vec<String>,
    modified: Modified,
    /// When `modified` was last asked about (`LOOK_EVERY`): None, to ask at the loop's next turn whatever the time.
    looked: Option<Instant>,
    config: Config,
    sampler: Sampler,
    /// `tap=.. taskbar=..` of the TAP state our config was last applied to.
    applied: Option<String>,
    retry_apply: Instant,
    /// The microphone's consent store, watched for changes: None until it opens (it isn't there before an app has used
    /// the mic, and then it's tried again once a second, while hot-mic is on).
    mic: Option<MicWatch>,
    mic_unopened_said: bool,
    /// Whether `hot` may be out of date: the store is read only then, at the start and when its watch says it changed,
    /// as each read walks every app that ever used the mic. Unwatched: the watch couldn't be armed, so it's read once a
    /// second instead.
    mic_stale: bool,
    /// Who the consent store last said holds the mic: kept between its looks, as Windows' audio sessions are asked every second.
    consent_hot: Vec<String>,
    mic_unwatched: bool,
    /// Apps holding the mic (minus ignored ones).
    hot: Vec<String>,
    hot_since: Option<Instant>,
    /// Apps that let go of the mic, and when (shown "stopped N sec. ago" for `CLOSED_FOR`).
    mic_closed: Vec<(String, Instant)>,
    /// An app let go while the whole taskbar warned: settle into the label now rather than at `broad_ms`.
    settle_early: bool,
    app_names: HashMap<String, String>,
    /// What the TAP shows for the mic: (label, settled into local mode).
    mic_state: Option<(String, bool)>,
    /// Loudness and mute, read while the mic is hot; and what the TAP last got of each.
    mic_level: Option<hotmic::MicLevel>,
    next_level: Instant,
    sent_level: f32,
    sent_tide: f32,
    sent_muted: Option<bool>,
    alert_shown: bool,
    failures: u32,
    last_inject: Option<Instant>,
    toasts: Option<ToastFeed>,
    /// The look in force: Windows' light mode (with `theme = "auto"`), or the one configured.
    light: bool,
    /// Last problem logged, so a persistent one is logged once rather than every tick.
    last_note: String,
    watchdog: Watchdog,
    /// Whether the internet's there, for the cable guy; and when that was last looked at.
    outage: crate::outage::Watch,
    outage_looked: Option<Instant>,
    /// Whether something on the PC needs seeing to, for Captain Midnight.
    trouble: crate::trouble::Watch,
    /// Letting channel 3's crab out, and asking after him.
    crab: crate::crab::Watch,
    deals: crate::money::deals::Watch,
    /// The microwave, while it's out.
    microwave: crate::microwave::Watch,
    /// The moth that's sold on H$N, while it's bought.
    bug: crate::shop::bug::Watch,
    /// The meter reader, likewise; how far up the station's tank's members its owner is; and whether the taskbar's one stuck pixel is there.
    reader: crate::shop::reader::Watch,
    tier: Option<usize>,
    stuck: bool,
    /// The slow cooker, while it's bought.
    cooker: crate::cooker::Watch,
    /// The minute of peace and quiet that's been bought (shop/), if there's one.
    peace: Option<Peace>,
    /// Whether a claim for a meteor's been paid, and its owner told, while there's cover.
    claims: Option<usize>,
    /// What the PC's playing, for channel 1's videos, and the listener they go by.
    playing: crate::playing::Playing,
    /// Paused from the tray: the stock taskbar until resumed.
    paused: bool,
    tray: Option<Tray>,
    /// The watchdog drill's stand-in was started (PMS_WATCHDOG_DRILL).
    drilled: bool,
    /// The frame-rate cap the TAP has (0 = none).
    fps: u32,
    updates: Updates,
    /// Since when the taskbar hasn't had our config (no TAP, or a TAP that can't see the taskbar's tree).
    unhooked_since: Option<Instant>,
    /// The toast feed waits for the next `apply` to (re)start it: at startup, after a resume or a TAP swap, or once it
    /// was stopped because the taskbar wasn't ours to show toasts on. Native banners are back meanwhile.
    toasts_parked: bool,
    /// Our TAP's build (`pms_tap::build_of` the pms_tap.dll beside us), which the TAP in explorer must match.
    tap_build: Option<String>,
    /// TAPs of another build we've tried to swap ours in for, in a row.
    swaps: u32,
    /// The TAP in explorer is of another build and wouldn't be swapped: it gets the rest of the config, but not the
    /// toasts (its protocol may differ); native banners stay until explorer restarts.
    stale_tap: bool,
    /// The explorer we've put in the log (`survey_shell`), and the taskbar software around it.
    surveyed: Option<u32>,
    taskbar_software: Vec<&'static system::Known>,
    /// Since when the shell has been up without the XAML taskbar we hook, and whether we've said why.
    no_taskbar_since: Option<Instant>,
    told_replaced: bool,
    /// Updates that install themselves: this version's trial, and the moment for the next one.
    switching: crate::switching::Switching,
    next_shell_check: Instant,
    /// The taskbar's failures in a row (`failed`).
    meter_failures: u32,
    /// The welcome window is up.
    welcoming: Arc<std::sync::atomic::AtomicBool>,
    /// Whether it's looked to see if NOVIDEO's window is due (once a run).
    novideo_looked: bool,
    /// The sample cards asked for since the loop's last turn (`sample_card`), for `pump_toasts` to show.
    samples: Vec<Sample>,
    /// The favorites that have gone live since the last card about that came on screen: who the next one names.
    live_news: Vec<String>,
    /// What PimpMyShell has to tell the user itself (notices.rs).
    notices: Notices,
    /// The config didn't load at the start: this one is empty (a stock taskbar), until a save that loads.
    stand_in: bool,
    /// When it was last worked out whether Explorer could do with a restart.
    explorer_checked: Option<Instant>,
    /// What watches PimpMyShell's own programs' memory, and Windows' notification service.
    leaks: crate::leaks::Watch,
    /// Since when the TAP's pipe has been something else's (`not_explorers`).
    impostor_since: Option<Instant>,
    /// Since when it's been an Explorer's that isn't the taskbar's (`between_explorers`).
    between_since: Option<Instant>,
    /// Trouble that's tried again by itself has been told of, this run: the tray says it from then on.
    told_trouble: bool,
    /// PMS_PANIC_DRILL, PMS_CRASH_DRILL (crash.rs).
    drill: crate::crash::Drill,
    /// Who's using what, while someone looks at a meter's tooltip (tops.rs), and nothing the rest of the time.
    tops: crate::tops::Watch,
    /// The TAP has said what it's looking at has changed since it was last asked (`LOOKING_EVENT`, or `looking=` in its status);
    /// and the number of its last answer.
    looking_changed: bool,
    looking_seq: Option<u64>,
}

/// How many times in a row a TAP of another build gets swapped for ours before we stop trying.
const MAX_SWAPS: u32 = 2;

/// How long something else may hold the TAP's pipe before we stop looking and say so (`not_explorers`).
const IMPOSTOR_AFTER: Duration = Duration::from_secs(10);
/// How long an Explorer that isn't the taskbar's may hold it before its TAP's asked to let go (`between_explorers`): one going away
/// takes a few seconds, more when something holds it up.
const BETWEEN_AFTER: Duration = Duration::from_secs(20);

/// How long the taskbar may go without our config (explorer restarting, say) before notification banners go back to
/// Windows: toasts the taskbar can't show must not vanish. Short, but past a re-apply's blink.
const TOAST_GRACE: Duration = Duration::from_secs(3);

/// Whether the settings are open: they hold this for as long as they run (pms-gui's model.rs).
fn settings_open() -> bool {
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!(r"Local\PimpMyShell.Settings")) } {
        Ok(h) => {
            unsafe { CloseHandle(h) }.ok();
            true
        }
        Err(_) => false,
    }
}

/// Software update (update.rs), the daemon's part: checks by itself (with `update_check` on) or from the tray, on a
/// thread of their own; tells of a new version once, with a notification and the tray menu; installs it only once
/// the user said yes to the menu's question.
struct Updates {
    /// The result of the check under way, once it's done.
    result: Arc<Mutex<Option<Result<update::Status, String>>>>,
    busy: bool,
    /// The check under way was asked for from the tray: its answer is told whatever it is.
    manual: bool,
    /// The check under way has this version, on trial, check its own release too: what it's proven by (`Switching`).
    own: bool,
    /// When the next check by itself is due (unix seconds).
    next: u64,
    /// What the last check found.
    found: Option<update::Status>,
    /// The version last told of (once a run each).
    told: Option<String>,
    /// The question whether to check by itself waits a while into a run, and is asked once a run until answered.
    since: Instant,
    asked: bool,
    /// A finished update's download was cleared away (a minute in: the installer that started this daemon still
    /// holds its files at first).
    tidied: bool,
    /// Checks by themselves that have failed since one last worked, this run; and whether that's been warned of (`update_warn`).
    failed: u32,
    warned: bool,
}

/// How long checks by themselves have to have kept failing before that's warned of: a PC that's offline a day or two needn't
/// hear about it.
const UPDATE_WARN_AFTER: u64 = 7 * 24 * 3600;

/// Whether a check by itself that's just failed is one to warn of: at once, when it's the download helper's sandbox that
/// couldn't be made (that won't go away by itself, and nothing else would tell); otherwise once three in a row have, and none
/// has worked for a week (or ever).
fn warn_of_failure(sandbox: bool, failed: u32, last_worked: Option<u64>, now: u64) -> bool {
    sandbox || failed >= 3 && last_worked.is_none_or(|t| now.saturating_sub(t) >= UPDATE_WARN_AFTER)
}

/// How long into a run the question about software update waits.
const UPDATE_QUESTION_AFTER: Duration = Duration::from_secs(60);
/// How long after it starts the daemon opens NOVIDEO's window, at the soonest, for somebody it hasn't asked who has a TV on the
/// taskbar (novideo.rs): long enough for the taskbar to be dressed first.
const NOVIDEO_QUESTION_AFTER: Duration = Duration::from_secs(15);
/// How long into a run a finished update's download is cleared away: by then the installer that started this
/// daemon has exited and let go of its files.
const UPDATE_TIDY_AFTER: Duration = Duration::from_secs(60);

/// In-taskbar toasts: where they come from, which native banners we turned off, and what is
/// on screen.
struct ToastFeed {
    /// Up once Windows lets us read notifications (`listening`); native banners stay meanwhile, and only our own
    /// cards (notices.rs) come to the deck.
    listener: Option<Listening>,
    next_listen: Instant,
    banners: Banners,
    /// Toasts waiting for the taskbar (it's being set up, or their app's had a card lately): one for each app at most, the newest,
    /// standing for the others (`queue_up`).
    queue: VecDeque<Incoming>,
    /// When each app's card last came, and when any did: for APP_GAP and CARD_GAP.
    last_card: std::collections::HashMap<String, Instant>,
    last_any: Option<Instant>,
    /// The cards on screen, oldest first; the last is in front, counting down to `showing_until`.
    deck: Vec<Incoming>,
    showing_until: Option<Instant>,
    /// Cards that left lately, with when, whose clicks we may still owe an activation.
    gone: VecDeque<(Incoming, Instant)>,
    /// The TAP said it shows no toast: once its last clicks are in, the deck is empty.
    tap_empty: bool,
    next_events: Instant,
    next_poll: Instant,
    /// Apps that could notify, being listed on a worker thread (`toasts::notifiers`).
    scan: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    next_scan: Instant,
    /// The toasts the taskbar has refused in a row.
    refusals: u32,
    /// Toasts are back with Windows (`give_back`) until then, and notices can't come through here meanwhile.
    given_back_until: Option<Instant>,
    /// How long the next `give_back` lasts.
    give_back_for: Duration,
}

impl ToastFeed {
    /// `n` waits for the taskbar: in place of one from the same app that's waiting already, standing for it and all it stood for.
    /// What has to be seen (a call, something with progress to show, a notice of PimpMyShell's) waits as itself. One with buttons
    /// (a chat app's Reply, say, on every message) joins too: the card has the newest's. Says whether it's one more card,
    /// rather than one more on a card.
    fn queue_up(&mut self, n: Incoming) -> bool {
        queue_up(&mut self.queue, n)
    }

    /// Whether `n` may come now, or waits (APP_GAP, CARD_GAP): what has to be seen never waits.
    fn may_come(&self, n: &Incoming, now: Instant) -> bool {
        may_come(n, &self.last_card, self.last_any, now)
    }

    /// Whether notifications are being read.
    fn is_listening(&self) -> bool {
        self.listener.as_ref().is_some_and(Listening::is_up)
    }

    /// Start listening for notifications: `listening`, or `not_listening`, once Windows has answered.
    fn listen(&mut self, cfg: &crate::config::Toasts, notices: &mut Notices, now: Instant) {
        match Listening::start(cfg.source == "database") {
            Ok(l) => self.listener = Some(l),
            Err(e) => self.not_listening(&e, true, notices, now),
        }
    }

    /// Windows lets us: native banners go (to the taskbar from now on), and so do the notices that said it couldn't.
    fn listening(&mut self, cfg: &crate::config::Toasts, notices: &mut Notices, now: Instant) {
        self.banners.suppress_known(|aumid| cfg.ignores("", aumid));
        self.scan = Some(scan_notifiers());
        self.next_scan = now + NOTIFIER_SCAN;
        if notices.is_raised("notification access") || notices.is_raised("toasts") {
            log("notifications can be read: toasts come to the taskbar");
        }
        notices.clear("notification access");
        // A taskbar that was refusing toasts has yet to show one: `shown` says when it's over.
        if self.refusals == 0 {
            notices.clear("toasts");
        }
    }

    /// It couldn't, or can't any more (its thread's ended): a notice says why, the banners are Windows' meanwhile, and it tries again in a
    /// while.
    fn not_listening(&mut self, e: &str, allowed: bool, notices: &mut Notices, now: Instant) {
        self.listener = None;
        self.scan = None;
        self.banners.restore();
        self.next_listen = now + LISTEN_RETRY;
        let notice = if allowed { notices::toasts_failed(e) } else { notices::notification_access() };
        if !notices.is_raised(notice.key) {
            log(format!("notifications stay with Windows: {e} (trying again every {}s)", LISTEN_RETRY.as_secs()));
        }
        notices.raise(notice);
    }

    /// Windows' notification service doesn't answer: the banners go back to it until it has, or what comes would be shown by nobody.
    fn unanswered(&mut self, notices: &mut Notices) {
        log("Windows' notification service isn't answering: banners are back with Windows until it does");
        self.scan = None;
        self.banners.restore();
        notices.raise(notices::toasts_failed("the notification service isn't answering"));
    }

    /// Windows stopped letting us read notifications: their banners go back to it, until `listen` works again.
    fn deafen(&mut self, notices: &mut Notices, now: Instant) {
        log("notification access turned off: banners are back with Windows");
        self.listener = None;
        self.scan = None;
        self.banners.restore();
        self.next_listen = now + LISTEN_RETRY;
        notices.raise(notices::notification_access());
    }

    /// The taskbar took a toast: whatever it was refusing before, that's over.
    fn shown(&mut self, notices: &mut Notices) {
        if self.refusals > 0 {
            self.refusals = 0;
            self.give_back_for = REFUSED_RETRY;
            notices.clear("toasts");
        }
    }

    /// The taskbar refused a toast. Should that go on, whether it's time to `give_back`: once it has, the first
    /// refusal after a retry is enough.
    fn refused(&mut self) -> bool {
        self.refusals += 1;
        self.refusals >= REFUSALS_ALLOWED
    }

    /// The taskbar won't take toasts: with native banners off they'd go missing, so they go back to Windows for a while.
    fn give_back(&mut self, error: &str, around: &[&str], notices: &mut Notices, now: Instant) {
        log(format!("the taskbar won't show toasts, so they're back to Windows for {} min: {error}", self.give_back_for.as_secs() / 60));
        self.given_back_until = Some(now + self.give_back_for);
        self.give_back_for = (self.give_back_for * 2).min(REFUSED_RETRY_MAX);
        self.listener = None;
        self.scan = None;
        self.queue.clear();
        self.deck.clear();
        self.showing_until = None;
        self.banners.restore();
        let _ = send("toast hide");
        if !notices.is_raised("toasts") {
            notices.raise(notices::toasts_refused(error, around));
        }
    }

    /// Clicks may still come: a card shows, or one left only just now.
    fn wants_events(&self, now: Instant) -> bool {
        !self.deck.is_empty() || self.gone.iter().any(|(_, at)| now.duration_since(*at) < LATE_CLICKS)
    }

    /// The card `id` the TAP took away (it was clicked or swiped): out of the deck, or from those just gone.
    fn take(&mut self, id: u32) -> Option<Incoming> {
        if let Some(i) = self.deck.iter().position(|n| n.id == id) {
            return Some(self.deck.remove(i));
        }
        let i = self.gone.iter().position(|(n, _)| n.id == id)?;
        self.gone.remove(i).map(|(n, _)| n)
    }

    /// Takes card `id` off the deck before its time, if it's there: what it says is over. The one behind it comes forward. The name
    /// it had on it.
    fn withdraw(&mut self, id: u32, cfg: &crate::config::Toasts, now: Instant) -> Option<String> {
        let at = self.deck.iter().position(|n| n.id == id)?;
        let was_front = at + 1 == self.deck.len();
        let n = self.deck.remove(at);
        let next = self.deck.last().filter(|_| was_front).map(|m| front_ms(cfg, m, self.deck.len()));
        if let Err(e) = send(&format!("toast drop id={id}{}", next.map(|ms| format!(" ms={ms}")).unwrap_or_default())) {
            log(format!("toast drop: {e}"));
        }
        if was_front {
            self.showing_until = next.and_then(|ms| time_up(now, ms));
        }
        let app = n.app.clone();
        self.gone.push_back((n, now));
        Some(app)
    }
}

/// How long a card that comes forward stays: shorter while more wait behind it, Windows' long time for those that
/// ask for it, and 0 (no limit) for the kinds it keeps up until they're answered (alarms, calls, reminders).
/// ToastFeed::queue_up, on `queue`.
fn queue_up(queue: &mut VecDeque<Incoming>, mut n: Incoming) -> bool {
    let one_of_many = |m: &Incoming| !m.sticky && m.progress.is_none() && !Notices::is_ours(m.id);
    if one_of_many(&n)
        && let Some(waiting) = queue.iter_mut().find(|q| q.aumid == n.aumid && one_of_many(q))
    {
        n.more = waiting.more + 1;
        *waiting = n;
        return false;
    }
    queue.push_back(n);
    true
}

/// ToastFeed::may_come, by when each app's card last came (`last_card`) and when any did.
fn may_come(n: &Incoming, last_card: &std::collections::HashMap<String, Instant>, last_any: Option<Instant>, now: Instant) -> bool {
    let urgent = n.sticky || Notices::is_ours(n.id);
    let app_lately = last_card.get(&n.aumid).is_some_and(|at| now.duration_since(*at) < APP_GAP);
    let any_lately = last_any.is_some_and(|at| now.duration_since(at) < CARD_GAP);
    urgent || !(app_lately || any_lately)
}

/// How long card `n` stays in front, with `deck` cards up: PTV's two as the settings give them (`ptv_went_ms`,
/// `ptv_flushed_ms`), however they're drawn, sample or real. With more behind it, somebody's gone is as brief as any news
/// (at most `QUEUED_TOAST_MS`); a flush, news of every few days, keeps its whole time, as a long card does.
fn front_ms(cfg: &crate::config::Toasts, n: &Incoming, deck: usize) -> u32 {
    if let Some(kind) = n.ptv_kind().filter(|_| !n.sticky) {
        let ms = cfg.ptv_ms(kind).unwrap_or(cfg.duration_ms);
        return if kind == Sample::Went && deck > 1 { ms.min(QUEUED_TOAST_MS) } else { ms };
    }
    match (n.sticky, n.long, deck > 1) {
        (true, ..) => 0,
        (_, true, _) => cfg.duration_ms.max(LONG_TOAST_MS),
        (_, false, true) => cfg.duration_ms.min(QUEUED_TOAST_MS),
        (_, false, false) => cfg.duration_ms,
    }
}

/// How a card looks, as the TAP's `style=`: a sample as its kind does, whatever the settings say; PTV's cards their own way (a
/// window on space, where the card has one), or gold, or as the rest.
fn card_style(cfg: &crate::config::Toasts, n: &Incoming) -> &'static str {
    match (n.sample, n.ptv, cfg.ptv_style.as_str(), n.scene) {
        (Some(kind), ..) => kind.style(),
        (None, true, "space", Some(scene)) => scene,
        (None, true, "pimped", _) => "pimped",
        _ if cfg.pimped() => "pimped",
        _ => "",
    }
}

/// The card for notice `n` of ours, under `logo` (PimpMyShell's, or PTV's for what PTV tells you). One with a picture of who it's
/// about (a favorite that's gone live) shows that where the logo would be, round, as Windows' own cards show somebody's, and
/// the logo small beside the name.
fn notice_card(id: u32, n: &Notice, logo: Option<PathBuf>) -> Incoming {
    let mut card = Incoming::own(id, &n.title, &n.body, logo);
    (card.ptv, card.scene, card.app) = (n.ptv, n.scene, if n.ptv { "PTV".into() } else if n.pimpbox() { "PIMPBOX".into() } else { card.app });
    card.long = !n.brief;
    if n.key == notices::UPGRAYEDD {
        let [him, plate] = tray::upgrayedd_art();
        (card.app, card.icon, card.logo, card.circle, card.image) = ("UPGRAYEDD".into(), card.logo.take(), Some(him), true, Some(plate));
    }
    if let Some(face) = &n.face {
        (card.icon, card.logo, card.circle) = (card.logo.take(), Some(face.clone()), true);
    }
    card
}

/// When a card shown now for `ms` leaves: never, for 0.
fn time_up(now: Instant, ms: u32) -> Option<Instant> {
    (ms > 0).then(|| now + Duration::from_millis(ms as u64))
}

/// List the apps that could notify, off the main loop.
fn scan_notifiers() -> std::sync::mpsc::Receiver<Vec<String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let _ = tx.send(toasts::notifiers());
    });
    rx
}

/// Start the feed if the config asks for one; otherwise undo banner changes a previous run
/// (maybe one that crashed) left behind. It listens for notifications from its first pump (`listen`).
fn toast_feed(config: &Config) -> Option<ToastFeed> {
    // Start from the user's own settings (a changed ignore list must take effect); `listen` re-suppresses.
    let mut banners = Banners::load();
    banners.restore();
    config.toasts()?;
    let now = Instant::now();
    Some(ToastFeed {
        listener: None,
        next_listen: now,
        banners,
        queue: VecDeque::new(),
        last_card: std::collections::HashMap::new(),
        last_any: None,
        deck: Vec::new(),
        showing_until: None,
        gone: VecDeque::new(),
        tap_empty: false,
        next_events: now,
        next_poll: now,
        scan: None,
        next_scan: now,
        refusals: 0,
        given_back_until: None,
        give_back_for: REFUSED_RETRY,
    })
}

/// Lines of the settings that aren't settings: left out, and the rest loaded. Said in the log as the error has it, in English,
/// rather than in the words a person's told, which are in the language of now; the settings window shows them.
fn note_ignored(path: &Path, config: &Config) {
    for e in &config.issues {
        let p = crate::problem::Problem::of(path, e);
        log(format!("{}: {} (ignored; the rest loaded)", p.line.map_or("the settings".into(), |n| format!("line {n}")), e.trim().replace('\n', " | ")));
    }
}

/// When the settings, the favorites and the network settings were last written, each: any of them changing is a reload, even to a
/// time older than another's.
type Modified = [Option<SystemTime>; 3];

/// How long after one look at when they were written the next is, at the soonest.
const LOOK_EVERY: Duration = Duration::from_millis(750);

fn modified(path: &Path) -> Modified {
    let when = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    [when(path), when(&config::watchlist_path(path)), when(&config::network_path(path))]
}

/// `key=value` field of a status line.
fn field<'a>(status: &'a str, key: &str) -> Option<&'a str> {
    status.split_whitespace().find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

impl Daemon {
    fn note(&mut self, msg: String) {
        if msg != self.last_note {
            log(&msg);
            self.last_note = msg;
        }
    }

    fn reload_if_changed(&mut self) {
        // The loop turns eight times a second and more, and asking Windows when three files were written is nine file
        // operations each time: that was most of what the daemon asked of the disk while nothing was happening (a trace had
        // 167 file operations a second, 75 of them these). A change is still taken up within a second.
        if self.looked.is_some_and(|at| at.elapsed() < LOOK_EVERY) {
            return;
        }
        self.looked = Some(Instant::now());
        let m = modified(&self.path);
        if m == self.modified {
            return;
        }
        // Taken away while we run, as for a fresh start: that's the defaults, as it is on a first run, not a file that won't load.
        if !self.path.exists() && config::is_default(&self.path) {
            match config::ensure(&self.path) {
                Ok(()) => log("the settings file went: starting again from the defaults"),
                Err(e) => log(format!("the settings file went, and couldn't be made again: {e}")),
            }
        }
        let m = modified(&self.path);
        self.modified = m;
        // Most of what a save can change has nothing to do with the meters: a Twatch TV's favorites, say.
        let keep = |c: &Config| !self.stand_in && crate::meters::same_sampler(&self.config, c);
        match config::load(&self.path).and_then(|c| if keep(&c) { Ok((c, None)) } else { Sampler::new(&c).map(|s| (c, Some(s))) }) {
            Ok((config, sampler)) => {
                log(format!("reloaded {}", self.path.display()));
                note_ignored(&self.path, &config);
                crate::shop::shelf::hand_in_whats_gone(&config);
                self.notices.clear("config");
                config::remember_good(&self.path);
                self.check_watchlist();
                self.stand_in = false;
                crate::net::follow(&config);
                crate::efficiency::own(&config);
                if config.language != self.config.language {
                    crate::speak(&config.language);
                    log(format!("speaking {}", crate::lang::language().code));
                    // What's up says it the new way: the TAP's remotes when they next look, the TVs' lines as they're next told,
                    // the tray's tip now. Cards already up, and the PIMPBOX while it runs, keep the words they came with.
                    if self.active() && self.applied.is_some() {
                        self.tell_language();
                    }
                    self.sync_tray();
                }
                let old = std::mem::replace(&mut self.config, config);
                // The studio, in a sandbox that's switched off now or out of one that's switched on, ended first (it's started again
                // as the settings say): its sandbox isn't taken down from under it.
                self.tvs.follow_sandbox();
                // A sandbox switched off is taken down: its container, and what it was let into of your folders.
                for helper in crate::sandbox::Helper::ALL {
                    if old.sandboxed(helper) && !self.config.sandboxed(helper) {
                        match crate::sandbox::take_down(helper) {
                            Ok(()) => log(format!("sandbox: {}'s is switched off, and taken down", helper.key())),
                            Err(e) => log(format!("sandbox: {}'s is switched off, but couldn't be taken down: {e}", helper.key())),
                        }
                    }
                }
                let same_meters = sampler.is_none();
                if let Some(sampler) = sampler {
                    self.sampler = sampler;
                }
                let new = &self.config;
                if old.toasts != new.toasts {
                    if let Some(mut feed) = self.toasts.take() {
                        feed.banners.restore();
                        // Cards on screen go with the feed: the TAP keeps a card up until we drop it.
                        if !feed.deck.is_empty()
                            && let Err(e) = send("toast hide")
                        {
                            log(format!("couldn't take the toasts down: {e}"));
                        }
                    }
                    // Started now only while the taskbar has our config; otherwise `apply` starts it.
                    self.toasts = if self.active() && self.applied.is_some() && !self.stale_tap { toast_feed(&self.config) } else { None };
                    if self.toasts.is_none() && self.config.toasts().is_some() {
                        self.toasts_parked = self.active() && !self.stale_tap;
                    }
                }
                // Apply only what changed, so editing (say, from the GUI) doesn't flash the whole
                // taskbar back to stock and rebuild everything on every save. That goes for the meters
                // too: the new sampler knows nothing of the old strip, but it says everything again
                // anyway, and a strip that's the same needn't be built again. Building it costs the
                // taskbar a moment, and Explorer some memory it never gives back.
                if self.applied.is_none() {
                    return;
                }
                // Read again, for what it now ignores.
                if old.hotmic != new.hotmic {
                    self.mic_stale = true;
                }
                let plan = reload_plan(&old, new, self.light, same_meters && !self.strip.is_empty(), self.mic_state.is_some());
                let mut cmds = plan.cmds;
                if plan.mic_again {
                    self.mic_state = None;
                    self.sent_muted = None;
                    self.sent_level = -1.0;
                    self.sent_tide = -1.0;
                }
                // The strip as it's been told, for comparing with the next one.
                if let Some(at) = plan.mic_at {
                    for line in self.strip.iter_mut().filter(|l| l.starts_with("meters micat ")) {
                        *line = format!("meters micat {at}");
                    }
                }
                if let Some(on) = plan.toptips {
                    for line in self.strip.iter_mut().filter(|l| l.starts_with("meters toptips ")) {
                        *line = crate::meters::toptips(on);
                    }
                }
                // Switched off while someone looks: it all stops. A new sampler knows nothing of what was looked at: it starts again
                // from what the TAP says is.
                if !self.config.meter_top_users || !same_meters {
                    self.stop_looking();
                    self.looking_changed = self.config.meter_top_users;
                }
                if !same_meters {
                    let strip = self.sampler.define(&self.config.meter_height, &self.config.bar_height, self.config.mic_position(), self.config.meter_top_users);
                    if strip != self.strip {
                        cmds.extend(strip.iter().cloned());
                        self.strip = strip;
                        // It goes with the old strip.
                        self.stuck = false;
                    }
                }
                if cmds.is_empty() {
                    return;
                }
                let batch = std::iter::once("batch".to_string()).chain(cmds.iter().map(|c| crate::quote(c))).collect::<Vec<_>>().join(" ");
                match send(&batch) {
                    Ok(r) if !r.lines().any(|l| l.starts_with("error")) => self.sync_mic(),
                    Ok(e) | Err(e) => {
                        log(format!("couldn't apply the reloaded config ({e}): applying all of it again"));
                        self.applied = None;
                        self.retry_apply = Instant::now();
                    }
                }
            }
            Err(e) => {
                log(format!("the config didn't load, so the previous one stays: {e}"));
                self.notices.raise_in(notices::config(&self.path, &e, !self.stand_in), CONFIG_NOTICE_AFTER);
            }
        }
    }

    fn fail(&mut self, e: String) {
        self.failures += 1;
        self.note(format!("the TAP failed ({}/{MAX_FAILURES}): {e}", self.failures));
        if self.failures >= MAX_FAILURES {
            self.inject();
        }
    }

    fn inject(&mut self) {
        self.inject_tap(false);
    }

    /// What a remote's asked for goes into the settings as they are in the file now, and `change` makes it: what's running may be
    /// older than the file (the settings window may have saved since the last reload), and writing that out would undo the save.
    /// The write lock keeps the settings window from saving between this reading and writing. Not while the file doesn't load:
    /// then it's somebody's edit, half done or gone wrong, and is left as it is. Nor over a newer PimpMyShell's file (config.rs,
    /// `newer`). What was asked is let go, and said. Everything goes on from the save as if the settings window had made it.
    /// Whether it was saved.
    fn save_what_was_asked(&self, who: &str, change: impl FnOnce(&mut Config)) -> bool {
        let _writing = config::WriteLock::take();
        let mut config = match config::load(&self.path) {
            Ok(c) => c,
            Err(e) => {
                log(format!("{who}: not saved, as the settings file doesn't load just now and is left as it is ({e})"));
                return false;
            }
        };
        change(&mut config);
        config::save(&self.path, &config).inspect_err(|e| log(format!("{who}: couldn't save that: {e}"))).is_ok()
    }

    /// The Media Pimpers in windows of their own (pimper.rs): one pinned opens at once, and once a second the rest are seen to.
    fn mind_the_pimpers(&mut self, tick: bool) {
        let pinned = self.tvs.take_pinned();
        if tick || !pinned.is_empty() {
            let active = self.active();
            let sets = if active { crate::tv::set_names(&self.config) } else { Vec::new() };
            self.pimpers.follow(&sets, active, pinned);
        }
    }

    /// What a TV's remote asked for that's in the settings: the file gets it.
    fn do_what_the_tvs_asked(&mut self) {
        // A signal picked from the Media Pimper card's View menu (feed/analog.rs), which the feeds have already.
        if let Some(signal) = self.tvs.take_signal_asked() {
            self.save_what_was_asked("Media Pimper", |config| config.pimper_signal = signal.to_string());
        }
        // Global illumination switched from Number One's card.
        if self.tvs.take_gi_asked() {
            self.save_what_was_asked("Number One", |config| {
                let mut iss = config.iss.clone().unwrap_or_default();
                iss.gi = !iss.gi;
                config.iss = Some(iss);
            });
        }
        // Bought on the shopping channel, or sent back.
        for (item, bought) in self.tvs.take_shopped() {
            if item == crate::shop::Item::Peace {
                if bought && self.active() {
                    self.peace = Some(Peace::Bought(Instant::now()));
                }
                continue;
            }
            if crate::shop::shelf::by_itself(item, bought) || !self.save_what_was_asked("H$N", |config| crate::shop::shelf::serve(item, bought, config)) {
                continue;
            }
            if !bought {
                crate::shop::shelf::hand_in(item);
            }
            match item {
                // How they'll come now, for whoever's just paid nothing for it.
                crate::shop::Item::Toaster => self.samples.push(if bought { notices::Sample::Pimped } else { notices::Sample::Standard }),
                crate::shop::Item::Pot if !bought => self.crab.let_out(),
                _ => {}
            }
            // It's as it says at once.
            self.looked = None;
        }
        let asked = self.tvs.take_asked();
        if asked == crate::tv::Asked::default() {
            return;
        }
        self.save_what_was_asked("TV", |config| {
            if asked.add_tv {
                crate::tv::add_tv(config);
            }
            for name in &asked.nuked {
                crate::tv::nuke_tv(config, name);
            }
            if let Some(video) = asked.video {
                config.pimpbox.get_or_insert_with(Default::default).video = video.into();
            }
        });
    }

    /// Restarts Explorer if you've asked for that, on a thread, as it takes seconds: what happens to the taskbar after that is what
    /// happens after any restart. It's never done unasked. All that happens by itself is a notification, when it's holding a lot of ours.
    fn look_after_explorer(&mut self) {
        use std::sync::atomic::AtomicBool;
        static RESTARTING: AtomicBool = AtomicBool::new(false);
        if std::fs::remove_file(crate::explorer::request_file()).is_ok() && !RESTARTING.swap(true, Ordering::Relaxed) {
            self.notices.clear("explorer");
            std::thread::spawn(|| {
                if let Err(e) = crate::explorer::restart() {
                    log(format!("Explorer restart: {}", e.words(0)));
                }
                RESTARTING.store(false, Ordering::Relaxed);
            });
        }
        let now = Instant::now();
        if self.explorer_checked.is_some_and(|at| now.duration_since(at) < EXPLORER_LOOK_EVERY) {
            return;
        }
        self.explorer_checked = Some(now);
        let Some(pid) = taskbar_pid().filter(|_| self.config.notify_explorer) else { return self.notices.clear("explorer") };
        let (taps, memory) = (system::loaded_taps(pid).map_or(0, |t| t.len()), crate::explorer::memory(pid));
        if !crate::explorer::worth_it(taps, memory) {
            self.notices.clear("explorer");
        } else if !self.notices.is_raised("explorer") {
            log(format!("Explorer has {taps} TAPs loaded and uses {} MB: a notice suggests restarting it", memory >> 20));
            self.notices.raise(notices::explorer_heavy(taps, memory >> 20));
        }
    }

    /// Says what's wrong with the watchlist, or that nothing is any more.
    fn check_watchlist(&mut self) {
        let bad = config::watchlist_trouble(&self.path);
        if bad.is_empty() {
            self.notices.clear("watchlist");
        } else {
            self.notices.raise(notices::watchlist(&config::watchlist_path(&self.path), &bad));
        }
        self.check_network();
        self.check_issues();
    }

    /// Settings that couldn't be used (config.rs, `leniently`): said, while the file has any. And a file from a newer PimpMyShell,
    /// which this one won't save over: said, while it is one.
    fn check_issues(&mut self) {
        match config::newer(&self.path).filter(|_| !self.stand_in) {
            Some(version) => {
                if !self.notices.is_raised("newer settings") {
                    log(format!("the settings are from a newer PimpMyShell (config_version {version}; this one knows up to {}): they aren't saved over", config::CONFIG_VERSION));
                    self.notices.raise(notices::newer_settings(&self.path));
                }
            }
            None => self.notices.clear("newer settings"),
        }
        if self.config.issues.is_empty() || self.stand_in {
            self.notices.clear("settings issues");
        } else {
            self.notices.raise(notices::settings_issues(&self.path, &self.config.issues));
        }
    }

    /// The network settings won't load, so nothing goes online (config.rs, NETWORK_UNREAD): said, while something's expected to,
    /// update checks or a Twatch TV. Downloads are asked for in the settings, which say so there.
    fn check_network(&mut self) {
        let expected = self.config.update_check == Some(true) || self.config.meters.iter().any(|m| m.set.as_deref() == Some("twatch"));
        match config::network_trouble(&self.path).filter(|_| expected) {
            Some(e) => {
                log(format!("{}: {}; nothing goes online until it's fixed", config::network_path(&self.path).display(), config::unquoted(&e)));
                self.notices.raise(notices::network_settings(&config::network_path(&self.path), &e));
            }
            None => self.notices.clear("network"),
        }
    }

    /// One more Twatch TV, sets coming by themselves switched off or on, a different quality or volume for all of them, and news
    /// of favorites going live.
    fn do_what_the_sets_asked(&mut self) {
        let asked = crate::twatch::take_asked();
        if asked.add_set || asked.more_sets.is_some() || !asked.removed.is_empty() || !asked.quality.is_empty() || !asked.volume.is_empty() {
            if let Some((how_many, on)) = asked.more_sets {
                log(format!("Twatch TV: up to {how_many} sets that come by themselves, switched {}, from the taskbar", if on { "on" } else { "off" }));
            }
            for (name, _) in &asked.removed {
                log(format!("{name}: taken off the taskbar from its remote"));
            }
            // Not saved or saved, the rest of what the sets asked is still done.
            self.save_what_was_asked("Twatch TV", |config| {
                if asked.add_set {
                    crate::twatch::add_set(config);
                }
                if let Some((how_many, on)) = asked.more_sets {
                    crate::twatch::set_more_sets(config, how_many, on);
                }
                for (name, fixed) in &asked.removed {
                    crate::twatch::remove_set(config, name, *fixed);
                }
                crate::twatch::step_quality(config, &asked.quality);
                crate::twatch::step_volume(config, &asked.volume);
            });
        }
        if !asked.went_live.is_empty() {
            // If the card about the ones before is still to come (Windows is holding notifications back, say), this one takes
            // its place and names them too: nobody's news is lost to somebody else's.
            if !self.notices.is_waiting(notices::FAVORITE_LIVE) {
                self.live_news.clear();
            }
            for handle in asked.went_live {
                if !self.live_news.contains(&handle) {
                    self.live_news.push(handle);
                }
            }
            // With the first one's own picture, if the settings have those and it's been fetched.
            let face = self.live_news.first().and_then(|first| crate::twatch::face(&self.config, first));
            self.notices.raise(notices::favorite_live(&self.live_news, face));
        }
        if self.tvs.take_spared() {
            self.notices.raise(notices::console_spared());
        }
        // ROCK in software, because the graphics card's OpenGL fell over as it started: each fall, and one from before, once.
        if let Some(f) = self.tvs.take_rock_software() {
            self.notices.raise(notices::rock_software(&f));
        }
        if let Some((played, game)) = self.tvs.take_attract_news() {
            self.notices.raise(notices::attract_stopped(played, &game));
        }
        // The PIMPBOX's achievements unlocked: on one card with those on the last, if that's still to come on screen.
        if let Some(card) = self.tvs.achievements(self.notices.is_waiting(notices::ACHIEVEMENTS)) {
            self.notices.raise(card);
        }
        if let Some(level) = self.tvs.take_flushed() {
            self.notices.raise(notices::iss_flushed(level));
        }
        // Jetsung Wang's interview started on a TV, his jacket reflecting the missing texture: NOVIDEO nags.
        if self.tvs.take_interview_began() && crate::novideo::nag_due() {
            self.notices.raise(notices::novideo_missing());
        }
        if let Some((level, by)) = self.tvs.take_went() {
            self.notices.raise(notices::iss_went(level, by));
        }
        if let Some(over) = self.tvs.take_pass() {
            self.notices.raise(notices::iss_over(&over));
        }
        self.watch_the_internet();
    }

    /// Whether the internet's there, each second, for the cable guy: only while there's a TV for him to come on, and the settings have
    /// him.
    fn watch_the_internet(&mut self) {
        if !self.config.cable_guy || crate::tv::sets(&self.config) == 0 {
            return self.outage.rest();
        }
        if !self.active() {
            return self.outage.pause();
        }
        if self.outage_looked.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.outage_looked = Some(Instant::now());
        match self.outage.look() {
            None => {}
            Some(crate::outage::News::Out) => {
                log("the internet's out: the cable guy's on his way");
                // Out again before it was told it was back: that isn't news any more.
                self.notices.clear(notices::CABLE_BACK);
            }
            Some(crate::outage::News::Found(why)) => log(format!("the internet's out: {}", why.name())),
            Some(crate::outage::News::Back(seconds, why)) => {
                log(format!("the internet's back, after {seconds} s ({})", why.map_or("nobody found out why", crate::outage::Why::name)));
                if seconds >= crate::outage::WORTH_TELLING {
                    self.notices.raise(notices::cable_back(seconds, why));
                }
            }
            Some(crate::outage::News::Pretended(why)) => {
                log(format!("the cable guy's been, as asked, with nothing wrong (he said {})", why.name()));
                self.notices.raise(notices::cable_back(crate::outage::WORTH_TELLING, Some(why)));
            }
        }
    }

    /// Whether something on the PC needs seeing to, for Captain Midnight to break into the TVs about it: only while there's one for him, the
    /// settings have him, and somebody's there to see it (`in_sight`: no game's in front, and nothing covers the taskbar).
    fn watch_for_trouble(&mut self, in_sight: bool) {
        if !self.config.captain_midnight || !self.active() || crate::tv::sets(&self.config) == 0 {
            return self.trouble.rest();
        }
        if let Some((trouble, made_up)) = self.trouble.look(in_sight && crate::money::here()) {
            log(format!("Captain Midnight breaks into the TVs about {}{}", trouble.kind(), if made_up { ", as asked: it's made up" } else { "" }));
            crate::trouble::begin(trouble);
        }
    }

    /// Lets channel 3's crab out for a walk now and then, and hears when he's back: only while there's a TV for him to climb out of,
    /// the settings let him, and the taskbar's there to walk on; and by himself, only where somebody's there to see it (`in_sight`, as
    /// for Captain Midnight), and neither he nor the cable guy's on the TVs.
    fn mind_the_crab(&mut self, in_sight: bool) {
        if !self.config.crab_gets_out || !self.active() || self.applied.is_none() || crate::tv::sets(&self.config) == 0 {
            return self.crab.rest(send);
        }
        let quiet = crate::outage::now().is_none() && crate::trouble::now().is_none();
        self.crab.look(&self.config, in_sight && quiet && !self.reader.about() && crate::money::here(), send);
    }

    /// H$N's meter reader, while he's bought: in once a day, where there's somebody to let him in, and nobody else is out on the taskbar.
    fn mind_the_reader(&mut self, in_sight: bool) {
        use crate::shop::reader::Day;
        let bought = crate::shop::bought(&self.config, crate::shop::Item::Reader);
        let ready = bought && self.active() && self.applied.is_some();
        let name = if ready { crate::tv::set_names(&self.config).into_iter().next() } else { None };
        let set = name.as_deref().map(|n| (n, crate::crab::by_the_right(&self.config, n)));
        let day = Day { bought, set, home: crate::money::here(), clear: in_sight && ready && crate::crab::now().is_none() };
        if let Some(card) = self.reader.look(&day, pms_screen::now_ms() as i64, send) {
            self.notices.raise(card);
        }
    }

    /// The pixel that's stuck, while it's bought: there with the meters, and gone with them.
    fn mind_the_pixel(&mut self) {
        let wanted = crate::shop::bought(&self.config, crate::shop::Item::Pixel) && self.active() && self.applied.is_some();
        if wanted != self.stuck && send(if wanted { "pixel on" } else { "pixel off" }).is_ok_and(|s| !s.starts_with("error")) {
            self.stuck = wanted;
        }
    }

    /// H$N's moth, while there is one: out where somebody's there to see it (`in_sight`), but for a PC on its battery, and while the crab's about.
    fn mind_the_bug(&mut self, in_sight: bool) {
        let bought = crate::shop::bought(&self.config, crate::shop::Item::Bug) && self.active() && self.applied.is_some();
        let names = if bought { crate::tv::set_names(&self.config) } else { Vec::new() };
        self.bug.look(bought, names.first().map(String::as_str), in_sight && crate::crab::now().is_none() && !self.reader.about() && crate::money::here(), send);
    }

    /// The notice about `key` is over, or there's another to say instead: its card goes, if it's still there.
    fn take_back(&mut self, key: &str) {
        let Some(id) = self.notices.card_of(key) else { return };
        if let (Some(f), Some(cfg)) = (self.toasts.as_mut(), self.config.toasts()) {
            f.queue.retain(|n| n.id != id);
            f.withdraw(id, cfg, Instant::now());
        }
        self.notices.clear(key);
    }

    /// The minute of peace and quiet, once it's bought: the stock taskbar, as the tray's Pause has it, and everything as it was after. Nobody
    /// has to wait for the end of it (the tray's Resume), and an app that listens ends it. And whether there'd be any to be had now.
    fn keep_the_peace(&mut self) {
        crate::shop::shelf::busy(!self.hot.is_empty() || self.twatch.heard() || crate::microwave::cooking() || self.tvs.played());
        match self.peace {
            // Paused by somebody meanwhile, or given up on: that's their peace, for as long as they like.
            Some(Peace::Bought(_)) if !self.active() => self.peace = None,
            Some(Peace::Bought(at)) if at.elapsed() >= SOLD_FOR => {
                log("paused for a minute");
                (self.paused, self.peace) = (true, Some(Peace::Here(Instant::now())));
                self.quiet();
            }
            Some(Peace::Here(since)) if !self.paused || !self.hot.is_empty() || since.elapsed() >= PEACE_FOR => {
                log("the minute's pause is over");
                self.peace = None;
                if std::mem::take(&mut self.paused) {
                    self.resume();
                }
                crate::shop::shelf::peace_is_over();
            }
            _ => {}
        }
    }

    /// The first claim that's paid is told of, with a card (the pile of chairs has the rest to say), and each tier of the tank's miles as
    /// it's come to: or once PimpMyShell's next running, if it wasn't.
    fn mind_the_claims(&mut self) {
        use crate::shop::{Item, When, shelf};
        let when = shelf::stock(&self.config).when;
        let ago = |what: When| Some(when[what as usize]).filter(|at| *at > 0).map(|at| pms_screen::now_ms() as i64 - at);
        let paid = ago(When::Cover).map(|ms| usize::from(crate::iss::skate::hits(ms) > 0));
        if shelf::come_to(&mut self.claims, paid, Item::For(crate::shop::Thing::LawnChair)).is_some() {
            self.notices.raise(notices::claim());
        }
        let tier = ago(When::Miles).map(|ms| crate::shop::tier(crate::shop::miles(ms)).0);
        if let Some(tier) = shelf::come_to(&mut self.tier, tier, Item::Miles) {
            self.notices.raise(crate::shop::tier_card(tier));
        }
    }

    /// The microwave: what's asked of it, and its DING.
    fn mind_the_microwave(&mut self) {
        if let Some(news) = self.microwave.look() {
            self.take_back(notices::MICROWAVE);
            if let crate::microwave::News::Ding(ding) = news {
                self.notices.raise(*ding);
            }
        }
        // With no widgets at all there's no strip for it to come out on: there is now.
        if crate::microwave::out()
            && self.sampler.is_empty()
            && let Ok(sampler) = Sampler::new(&self.config)
        {
            self.sampler = sampler;
            self.applied = None;
            self.retry_apply = Instant::now();
        }
    }

    /// Inject our TAP (detaching any other). `swap`: in place of a working one of another build; that, done, doesn't
    /// count toward the watchdog's re-injection limit (a swap that fails still counts as a failed injection).
    fn inject_tap(&mut self, swap: bool) {
        if self.last_inject.is_some_and(|t| t.elapsed() < INJECT_BACKOFF) {
            return;
        }
        if taskbar_pid().is_none() {
            self.note("waiting for the taskbar".into());
            self.no_taskbar();
            return;
        }
        self.no_taskbar_since = None;
        if !self.watchdog.may_hook(taskbar_pid(), Instant::now()) {
            return self.note("waiting for the new Explorer to settle before hooking it (the last one crashed in XAML)".into());
        }
        self.last_inject = Some(Instant::now());
        match inject() {
            Ok(msg) => {
                log(msg.replace('\n', "; "));
                self.failures = 0;
                self.applied = None;
                self.retry_apply = Instant::now();
                if let Some(why) = taskbar_pid().and_then(|pid| self.watchdog.injected(pid, !swap)) {
                    self.bench(why);
                }
            }
            Err(e) => {
                self.note(format!("couldn't inject the TAP: {e}"));
                if let Some(why) = self.watchdog.inject_failed(&e) {
                    self.bench(why);
                }
            }
        }
    }

    /// Puts the shell's versions and what's around it in the log, once per explorer: a report starts with these.
    fn survey_shell(&mut self) {
        let Some(pid) = system::shell_pid().filter(|&pid| self.surveyed != Some(pid)) else { return };
        self.surveyed = Some(pid);
        system::shell_report(pid).iter().for_each(log);
        self.taskbar_software = system::taskbar_software(pid);
    }

    /// The shell is up, but without the XAML taskbar we hook. We go on waiting (switched back, it just works), and
    /// once it's clear this isn't a slow start, say why nothing's happening.
    fn no_taskbar(&mut self) {
        let Some(pid) = system::shell_pid() else {
            self.no_taskbar_since = None;
            return;
        };
        let waited = self.no_taskbar_since.get_or_insert_with(Instant::now).elapsed();
        if self.told_replaced || waited < REPLACED_AFTER {
            return;
        }
        let replacer = system::taskbar_software(pid).into_iter().find(|k| k.role == system::Role::Replaces);
        if replacer.is_some() || waited >= NO_TASKBAR_AFTER {
            self.tell_replaced(replacer.map(|k| k.name));
        }
    }

    /// A bar of someone else's over a hidden taskbar: cards and meters would go on a taskbar nobody sees, so we stop.
    fn check_taskbar_hidden(&mut self, now: Instant) {
        if now < self.next_shell_check {
            return;
        }
        self.next_shell_check = now + SHELL_CHECK;
        if !self.active() || !system::taskbar_hidden() {
            return;
        }
        let Some(pid) = system::shell_pid() else { return };
        if let Some(k) = system::taskbar_software(pid).into_iter().find(|k| k.role == system::Role::Hides) {
            self.watchdog.bench(crate::watchdog::Why::of(says::KEYS_TAKEN, &[("name", &k.name)]), Kind::Elsewhere);
            self.quiet();
            let _ = send("detach");
            self.tell_replaced(Some(k.name));
        }
    }

    /// Explains that `name` runs the taskbar: in the log each run, on screen the first time (for that name).
    fn tell_replaced(&mut self, name: Option<&str>) {
        self.told_replaced = true;
        let who = name.unwrap_or("unknown");
        log(format!("no Windows 11 taskbar to hook (the taskbar is run by: {who})"));
        let told = pms_tap::data_dir().join(TOLD);
        if std::fs::read_to_string(&told).is_ok_and(|t| t.trim() == who) {
            return;
        }
        let _ = std::fs::write(&told, who);
        let notice = notices::taskbar_replaced(name);
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            notices::explain(&notice);
        });
    }

    /// Keep the watchdog on the explorer we're talking to, whether or not we injected it: a daemon started while a TAP
    /// was there already (after a restart of the daemon, say) watches it too.
    ///
    /// PMS_WATCHDOG_DRILL=<exe> watches a stand-in instead, started here, which crashes in a few seconds: the
    /// crash_dummy example, or a copy named pms_tap_*.exe to crash "in PimpMyShell's code". All that follows is
    /// real: the stock taskbar, the tray's warning, its Retry. (See examples/watchdog_drill.rs for the rest.)
    fn watch_explorer(&mut self) {
        if let Some(exe) = std::env::var_os("PMS_WATCHDOG_DRILL").map(PathBuf::from) {
            if !self.drilled {
                self.drilled = true;
                use std::os::windows::process::CommandExt as _;
                match pms_spawn::apart(|| std::process::Command::new(&exe).arg("8").creation_flags(CREATE_DEFAULT_ERROR_MODE.0).spawn()) {
                    Ok(c) => {
                        let app = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        log(format!("watchdog drill: watching {app} (pid {}) in place of Explorer; it crashes in 8 s", c.id()));
                        self.watchdog.watch(c.id(), &app);
                    }
                    Err(e) => log(format!("watchdog drill: {}: {e}", exe.display())),
                }
            }
            return;
        }
        if let Some(pid) = taskbar_pid().filter(|&pid| self.watchdog.watching() != Some(pid)) {
            self.watchdog.watch(pid, "explorer.exe");
        }
    }

    /// Whether we're dressing the taskbar: not paused, and the watchdog hasn't given up.
    fn active(&self) -> bool {
        !self.paused && self.watchdog.benched().is_none()
    }

    /// Back to the stock taskbar and native notifications, keeping the TAP (if any) inert.
    fn quiet(&mut self) {
        match send("reset") {
            Ok(r) => log(format!("stock taskbar: {r}")),
            Err(e) if crate::no_tap(&e) => {}
            Err(e) => log(format!("stock taskbar: TAP unreachable ({e})")),
        }
        if let Some(mut f) = self.toasts.take() {
            f.banners.restore();
        }
        self.applied = None;
        self.mic_state = None;
        self.mic_level = None;
        self.alert_shown = false;
        self.sync_tray();
    }

    fn resume(&mut self) {
        // The toast feed starts again once the config is applied again.
        self.toasts = None;
        self.toasts_parked = true;
        self.unhooked_since = None;
        self.applied = None;
        self.retry_apply = Instant::now();
        self.last_inject = None;
        self.swaps = 0;
        self.failures = 0;
        self.sync_tray();
    }

    /// The watchdog gave up on explorer: leave it be, and tell the user why, and until when. Trouble that's tried again by itself
    /// is told of once a run; after that, the tray says it.
    fn bench(&mut self, why: String) {
        // A version on trial that Explorer crashes with isn't one to leave there, benched: the one before it takes over, unbenched, as
        // it did nothing wrong.
        if self.switching.on_trial() && self.watchdog.bench_kind().is_some_and(|(kind, ..)| kind == Kind::Crash) {
            log(format!("this version is on trial, and {why}: going back to the one before it"));
            let _ = send("detach");
            ENDS_WITH.store(crate::supervisor::NOT_HERE, Ordering::Relaxed);
            return;
        }
        self.quiet();
        // A TAP that keeps failing goes inert for good (until a retry injects a fresh one).
        let _ = send("detach");
        // A crash's bench outlasts a crash of the daemon's own: a daemon Windows starts again doesn't hook Explorer again.
        let crash = self.watchdog.bench_kind().filter(|(kind, ..)| *kind == Kind::Crash).map(|(_, english, said)| (english.to_string(), said.to_string()));
        crate::lastrun::benched(crash.as_ref().map(|(english, said)| (english.as_str(), said.as_str())));
        let text = match self.watchdog.retry_in(Instant::now()) {
            Some(_) if std::mem::replace(&mut self.told_trouble, true) => return,
            Some(after) => {
                let minutes = after.as_secs().div_ceil(60);
                let when = if minutes <= 1 { says::IN_A_MINUTE.t().to_string() } else { says::IN_MINUTES.with(&[("n", &minutes)]) };
                says::STOPPED_RETRYING.with(&[("why", &why), ("when", &when)])
            }
            None => says::STOPPED_TEXT.with(&[("why", &why)]),
        };
        if let Some(t) = &self.tray {
            t.notify(says::STOPPED_TITLE.t(), &text);
        }
    }

    fn sync_tray(&self) {
        if let Some(t) = &self.tray {
            let update = match &self.updates.found {
                Some(update::Status::Ready { version, .. }) => Some(tray::Offer { version: version.clone(), ready: true }),
                Some(update::Status::InPlace { version }) => Some(tray::Offer { version: version.clone(), ready: true }),
                Some(update::Status::Available { version }) => Some(tray::Offer { version: version.clone(), ready: false }),
                _ => None,
            };
            t.set_state(tray::State { paused: self.paused, benched: self.watchdog.benched().map(str::to_string), update });
        }
    }

    /// Starts a check, unless one is under way. `manual`: asked for from the tray, rather than one by itself.
    fn check_update(&mut self, manual: bool) {
        if self.updates.busy {
            return;
        }
        self.updates.busy = true;
        self.updates.manual = manual;
        let itself = self.config.installs_updates() && update::installed() && update::can_itself() && crate::switching::SUPERVISED.load(Ordering::Relaxed);
        self.updates.own = !manual && self.switching.on_trial();
        let ask = update::Ask { install: update::installed() && !self.updates.own, automatic: !manual, force: false, latest: self.config.latest_channel(), itself, own: self.updates.own };
        let settings = self.path.clone();
        log(format!("update: checking the {} channel{}", if ask.latest { "latest" } else { "stable" }, if manual { ", as asked" } else { "" }));
        let result = self.updates.result.clone();
        let spawned = std::thread::Builder::new().name("update".into()).spawn(move || {
            // A check that panics is one that failed (the hook has said why), not one that's busy for good.
            let found = std::panic::catch_unwind(|| update::check(ask, &settings, &|_, _| {})).unwrap_or_else(|_| Err("the check stopped on an error of PimpMyShell's (the log has it)".into()));
            *result.lock().unwrap_or_else(|e| e.into_inner()) = Some(found);
        });
        if let Err(e) = spawned {
            self.updates.busy = false;
            log(format!("update: no thread for the check: {e}"));
        }
    }

    /// Software update's part of each tick: the question (once), the checks by themselves when due, and telling of
    /// what a finished check found.
    fn pump_updates(&mut self) {
        let now = update::unix_now();
        // On trial: well once it's been up a while, and then, once somebody's used it, it has to show it could be updated in its turn.
        let somebody = self.switching.on_trial() && crate::iss::idle() < Duration::from_secs(60) && !DISPLAY_OFF.load(Ordering::Relaxed) && !crate::money::locked();
        if self.switching.look(self.active() && self.applied.is_some() || self.paused || self.taken_by_another(), somebody) {
            self.updates.next = now;
        }
        // (Unless it isn't to look for any.)
        if self.switching.only_to_answer() && self.config.update_check != Some(true) {
            self.proven();
        }
        if matches!(self.updates.found, Some(update::Status::InPlace { .. })) && !self.config.installs_updates() {
            self.updates.found = None;
            self.switching.never_mind();
        }
        if let Some(update::Status::InPlace { version }) = &self.updates.found
            && self.switching.time_to_look()
            && crate::switching::unnoticed(self.around())
        {
            log(format!("update: nobody's about, so {version} takes over now"));
            ENDS_WITH.store(crate::supervisor::AGAIN, Ordering::Relaxed);
        }
        if !self.updates.tidied && self.updates.since.elapsed() >= UPDATE_TIDY_AFTER && !self.updates.busy {
            self.updates.tidied = true;
            if update::tidy() {
                self.notices.raise(notices::upgrayedd(notices::Upgrayedd::Been(crate::version::CURRENT)));
            }
        }
        // (Not while the config is a stand-in: the real one may well have the answer.)
        // NOVIDEO's window, for everybody it hasn't asked, as soon as there's a TV on the taskbar (P&D's where the jacket is): not
        // while the welcome's up, and a few seconds in. Somebody with no TV is asked once they've put one there.
        if !self.novideo_looked && !self.stand_in && self.updates.since.elapsed() >= NOVIDEO_QUESTION_AFTER && self.tvs.any() && !self.welcoming.load(Ordering::Acquire) {
            self.novideo_looked = true;
            if !crate::novideo::asked() && crate::novideo::missing() {
                crate::novideo::open("as it hasn't asked yet");
            }
        }
        if self.config.update_check.is_none()
            && !self.stand_in
            && !self.updates.asked
            && self.updates.since.elapsed() >= UPDATE_QUESTION_AFTER
            && !self.welcoming.load(Ordering::Acquire)
            // Not over NOVIDEO's window, nor while what it was asked to do is going on: one question at a time.
            && !crate::novideo::busy()
            && let Some(t) = &self.tray
        {
            self.updates.asked = true;
            t.ask_update_consent(self.config.latest_channel(), update::itself_here(&self.config));
        }
        // (One that's in place is looked for again: it may have been taken back since, or a newer one be out. And one that's waiting to be
        // clicked, where they may install themselves: it may have been approved since.)
        let waiting = matches!(self.updates.found, Some(update::Status::Ready { .. })) && !(self.config.installs_updates() && update::can_itself());
        if self.config.update_check == Some(true) && !self.updates.busy && !waiting && now >= self.updates.next {
            self.check_update(false);
        }
        let Some(result) = self.updates.result.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        self.updates.busy = false;
        let manual = std::mem::take(&mut self.updates.manual);
        let own = std::mem::take(&mut self.updates.own);
        /// What there is to tell of a check: Upgrayedd's news, and which version it's of, if any; or what's wrong, plainly.
        enum Told {
            His(Option<String>, Box<Notice>),
            Wrong(String, String),
        }
        let his = |version: &String, news| Some(Told::His(Some(version.clone()), Box::new(notices::upgrayedd(news))));
        use notices::Upgrayedd;
        let told = match result {
            Ok(status) => {
                update::checked();
                self.updates.failed = 0;
                self.updates.next = now + update::random_secs(update::EVERY);
                if own {
                    self.proven();
                    // It only looked, not taking anything while it was on trial itself: what there is, it gets in a while.
                    if !matches!(status, update::Status::UpToDate { .. }) {
                        if !self.switching.on_trial() {
                            self.updates.next = now + 10 * 60;
                        }
                        return;
                    }
                }
                // One that was ready, and isn't the one to have any more: it was taken back, or can't install itself after all.
                if !matches!(status, update::Status::InPlace { .. }) {
                    self.switching.never_mind();
                }
                log(match &status {
                    update::Status::UpToDate { stable } => format!("update: up to date (stable is {stable})"),
                    update::Status::Available { version } => format!("update: {version} is available (this copy can't install it)"),
                    update::Status::Ready { version, path, .. } => format!("update: {version} is downloaded and verified: {}", path.display()),
                    update::Status::InPlace { version } => format!("update: {version} is unpacked, tried and ready: it takes over once nobody's about, or at the next sign-in"),
                    update::Status::Stuck { version } => format!("update: {version} didn't install last time; not trying it again"),
                    update::Status::NotHere { version, .. } => format!("update: staying on {}, as {version} doesn't work here", crate::version::CURRENT),
                });
                let told = match &status {
                    update::Status::Ready { version, .. } => his(version, Upgrayedd::Ready(version)),
                    update::Status::InPlace { version } => his(version, Upgrayedd::Waiting(version)),
                    update::Status::Available { version } => his(version, Upgrayedd::Out(version)),
                    // Only a check by itself finds this (one asked for downloads it again).
                    update::Status::Stuck { version } => his(version, Upgrayedd::Stuck(version)),
                    // Told of once: that it's out, and that this copy can't take it.
                    update::Status::NotHere { version, news: true } => his(version, Upgrayedd::Out(version)),
                    update::Status::UpToDate { stable } if manual => Some(Told::His(None, Box::new(notices::upgrayedd(Upgrayedd::UpToDate { newest: stable, latest: self.config.latest_channel() })))),
                    _ => None,
                };
                self.updates.found = Some(status);
                told
            }
            Err(e) => {
                self.updates.next = now + update::random_secs(update::RETRY);
                log(format!("update: the check failed: {e}"));
                // A version that could never be updated again isn't one to stay on. (Not that the PC was offline: that says nothing of it.)
                if own && crate::outage::online() && self.switching.unanswered() {
                    log("this version is on trial, and can't look for updates: going back to the one before it");
                    ENDS_WITH.store(crate::supervisor::NOT_HERE, Ordering::Relaxed);
                    return;
                }
                if manual {
                    Some(Told::Wrong(says::CHECK_FAILED_TITLE.t().to_string(), e))
                } else {
                    // A sandbox that's switched off isn't why, whatever was said of it before.
                    use crate::sandbox::{Helper, trouble, wanted};
                    self.updates.failed += 1;
                    let sandbox = wanted(Helper::Fetch).then(|| trouble(Helper::Fetch)).flatten();
                    let warn = self.config.update_warn && !self.updates.warned && warn_of_failure(sandbox.is_some(), self.updates.failed, update::last_worked(), now);
                    warn.then(|| {
                        self.updates.warned = true;
                        log(format!("update: warned that checks by themselves aren't working ({} failed this run{})", self.updates.failed, if sandbox.is_some() { ", the sandbox" } else { "" }));
                        let text = match &sandbox {
                            Some(why) => crate::lang::update::WARN_SANDBOX.with(&[("why", why)]),
                            None => crate::lang::update::WARN_FAILING.with(&[("why", &e)]),
                        };
                        Told::Wrong(crate::lang::update::WARN_TITLE.t().to_string(), text)
                    })
                }
            }
        };
        self.sync_tray();
        match told {
            // A version is told of once a run, unless the user asked.
            Some(Told::His(version, news)) if manual || version.is_none() || self.updates.told != version => {
                self.updates.told = version.or(self.updates.told.take());
                self.take_back(notices::UPGRAYEDD);
                self.notices.raise(*news);
            }
            Some(Told::Wrong(title, text)) => {
                if let Some(t) = &self.tray {
                    t.notify(&title, &text);
                }
            }
            _ => {}
        }
    }

    /// Notices that are due while there's no deck to show them in, and none coming (toasts off in the config, the
    /// stock taskbar: paused, given up on, a TAP of another build, or one that can't see the taskbar a while now): a
    /// Windows notification says it instead. Once a second; with a deck, `pump_toasts` shows them.
    fn pump_notices(&mut self) {
        let unhooked = self.unhooked_since.is_some_and(|s| s.elapsed() >= TOAST_GRACE);
        let deck_coming = self.config.toasts().is_some() && self.active() && !self.stale_tap && !unhooked;
        let refused = self.toasts.as_ref().is_some_and(|f| f.given_back_until.is_some());
        let no_taskbar = self.no_taskbar_since.is_some_and(|s| s.elapsed() >= TOAST_GRACE);
        if !refused && !no_taskbar && (self.toasts.is_some() && !unhooked || deck_coming) {
            return;
        }
        let now = Instant::now();
        if !self.notices.any_due(now) {
            return;
        }
        for (_, n) in self.notices.due(now) {
            if !n.unlogged() {
                log(format!("notice, as a Windows notification: {}", n.key));
            }
            if let Some(t) = &self.tray {
                t.notify(&n.title, &n.hint);
            }
        }
    }

    /// Sample cards that were asked for and couldn't come, as there's no deck now (paused, the stock taskbar, toasts off or back
    /// with Windows): they don't come later, out of the blue. A Windows notification says so, as nothing else would.
    fn no_samples(&mut self) {
        if self.samples.is_empty() {
            return;
        }
        self.samples.clear();
        log("a sample card was asked for, but cards aren't in the taskbar now");
        if let Some(t) = &self.tray {
            t.notify(crate::lang::notices::SAMPLE_NONE_TITLE.t(), crate::lang::notices::SAMPLE_NONE_BODY.t());
        }
    }

    /// This version's trial is over, if it's well: Upgrayedd says it's here.
    fn proven(&mut self) {
        if self.switching.answered() {
            self.notices.raise(notices::upgrayedd(notices::Upgrayedd::Been(crate::version::CURRENT)));
        }
    }

    /// Whether another program has the taskbar: no fault of this version's. (That hooking it keeps failing may well be.)
    fn taken_by_another(&self) -> bool {
        self.told_replaced || self.watchdog.bench_kind().is_some_and(|(kind, ..)| kind == Kind::Elsewhere)
    }

    /// What's going on at the PC, for telling whether anybody would notice this version making way for another.
    fn around(&self) -> crate::switching::Around {
        crate::switching::Around {
            idle: crate::iss::idle(),
            dark: DISPLAY_OFF.load(Ordering::Relaxed) || crate::money::locked(),
            display_wanted: crate::switching::display_wanted(),
            covered: crate::games::taskbar_covered() || crate::pressure::now().game,
            listening: self.twatch.heard(),
            ours_open: self.twatch.twaterama_open() || self.pimpers.watched() || self.welcoming.load(Ordering::Acquire) || crate::novideo::busy() || self.updates.busy || settings_open() || self.toasts.as_ref().is_some_and(|f| !f.deck.is_empty()),
        }
    }

    /// The tray menu's Install, which the user said yes to, for `asked`: not for another that a check has found since.
    fn install_update(&mut self, asked: &str) {
        let found = match &self.updates.found {
            Some(update::Status::InPlace { version } | update::Status::Ready { version, .. }) => version.as_str(),
            _ => "",
        };
        if found != asked {
            log(format!("update: {asked} was to be installed, but it isn't what there is any more"));
            return self.sync_tray();
        }
        // One that's in place already only has to take over.
        if let Some(update::Status::InPlace { version }) = &self.updates.found {
            log(format!("update: {version} takes over now, as asked"));
            ENDS_WITH.store(crate::supervisor::AGAIN, Ordering::Relaxed);
            return;
        }
        let Some(update::Status::Ready { version, path, sha256 }) = self.updates.found.clone() else { return };
        log(format!("update: installing {version} from {}, as asked", path.display()));
        if let Err(e) = update::install(&path, &version, &sha256, false) {
            log(format!("update: {e}"));
            self.updates.found = None;
            self.sync_tray();
            if let Some(t) = &self.tray {
                t.notify(&says::NOT_INSTALLED_TITLE.with(&[("version", &version)]), &e);
            }
        }
        // Otherwise the installer stops this daemon, installs, and starts the new one, and settings it found open.
    }

    /// The answer to the question whether software update may check by itself: kept in the config.
    fn set_update_consent(&mut self, yes: bool) {
        log(format!("update: automatic checks {}", if yes { "turned on" } else { "turned off" }));
        if config::is_default(&self.path) {
            let _ = config::ensure(&self.path);
        }
        match config::set_top_level(&self.path, "update_check", if yes { "true" } else { "false" }) {
            // The reload picks it up; until then, as answered.
            Ok(()) => self.config.update_check = Some(yes),
            Err(e) => log(format!("update: couldn't keep the answer in the config: {e}")),
        }
        if yes {
            self.updates.next = update::next_check();
        }
    }

    /// A first run: all defaults, in the usual place, and no welcome yet. Its window asks the first questions, among them
    /// software update's, which waits for it. A config that isn't new has been through all this, and gets only what's new since
    /// it last looked, once.
    fn welcome(&mut self) {
        if !config::is_default(&self.path) {
            return;
        }
        let (mark, news) = (pms_tap::data_dir().join(WELCOMED), pms_tap::data_dir().join(NEWS_SEEN));
        let seen = news_seen();
        let first = !mark.exists() && config::untouched(&self.config);
        if !first && seen >= NEWS {
            let _ = std::fs::write(&mark, "");
            return;
        }
        let Some(exe) = std::env::current_exe().ok().map(|e| e.with_file_name("pms-gui.exe")) else { return };
        let (waiting, config) = (self.welcoming.clone(), self.path.clone());
        waiting.store(true, Ordering::Release);
        log(if first { "first run: the welcome" } else { "what's new, for somebody who's been here before" });
        std::thread::spawn(move || {
            // Started apart from the helpers (pms_spawn::apart), and waited for after.
            let started = pms_spawn::apart(|| std::process::Command::new(exe).arg(if first { "--welcome" } else { "--whats-new" }).arg(config).spawn());
            if let Err(e) = started.and_then(|mut gui| gui.wait()) {
                log(format!("no welcome: {e}"));
            }
            let _ = std::fs::write(&mark, "");
            let _ = std::fs::write(&news, NEWS.to_string());
            waiting.store(false, Ordering::Release);
        });
    }

    /// Something on the taskbar failed (`what`, a sentence). Once it's clearly not a blip, a notice asks for a report.
    fn failed(&mut self, what: says::Id, error: &str) {
        self.meter_failures += 1;
        if self.meter_failures == METER_FAILURES {
            log(format!("{} ({METER_FAILURES} times in a row): a notice asks for a report", what.of(0)));
            self.notices.raise(notices::problem(what.t(), error));
        }
    }

    /// *Shut up, computer*: clicks on notifications go ahead without asking, from now on.
    fn stop_confirming_clicks(&mut self) {
        match config::set_in_table(&self.path, "toasts", "confirm_clicks", "\"off\"") {
            Ok(()) => log("toast clicks no longer ask first"),
            Err(e) => log(format!("couldn't stop toast clicks asking first: {e}")),
        }
    }

    /// Looks at what PimpMyShell's own programs hold, and at Windows' notification service (leaks.rs): a leak is restarted,
    /// if the settings say it may be, or a notice asks; the service out of the ordinary is said, with its figures. True if
    /// it's this daemon that's to be started again.
    fn watch_memory(&mut self) -> bool {
        let found = self.leaks.look(Instant::now(), toasts::ARRIVED.load(Ordering::Relaxed), self.config.restart_notification_service);
        if let Some(busy) = &found.service {
            log(format!("Windows' notification service wrote {} MB in the last minute and holds {} MB, with {} notification(s) arriving meanwhile: a notice says so", busy.wrote >> 20, busy.holds >> 20, busy.arrived));
            self.notices.raise(notices::service_busy(busy));
        }
        if let Some(restarted) = &found.restarted {
            let how = if restarted.back { "Windows' notification service is running again" } else { "Windows' notification service hasn't started again" };
            log(format!("{how} ({} time(s) ended in the last hour){}", restarted.times, if restarted.tell { ": a notice says so" } else { "" }));
            if restarted.tell {
                // Another time's another card, even where it says the same as the last.
                self.notices.clear(notices::SERVICE);
                self.notices.raise(notices::service_restarted(restarted));
            }
        }
        let mut again = false;
        for leak in found.leaks {
            log(format!("{} (pid {}) holds {} MB, where the most it's held before is {} MB: {}", leak.program, leak.pid, leak.bytes >> 20, leak.usual >> 20, if self.config.restart_leaks { "it's restarted" } else { "a notice asks whether to restart it" }));
            if self.config.restart_leaks && !leak.program.eq_ignore_ascii_case("pms-gui.exe") && !leak.program.eq_ignore_ascii_case("pms.exe") {
                self.notices.raise(notices::leak_ended(&leak));
                again |= self.end_leak(leak.pid, &leak.program);
            } else {
                self.notices.raise(notices::leak(&leak));
            }
        }
        again
    }

    /// Ends `program` (process `pid`), which holds far too much memory: whoever started it starts it again. True if it's
    /// this daemon: then it's for the loop to end, and the supervisor to start another.
    fn end_leak(&mut self, pid: u32, program: &str) -> bool {
        if pid == std::process::id() {
            log("the daemon is started again, to give back the memory it holds");
            ENDS_WITH.store(crate::supervisor::AGAIN, Ordering::Relaxed);
            return true;
        }
        match crate::leaks::end(pid, program) {
            Ok(()) => log(format!("{program} (pid {pid}) was ended, to give back the memory it held; what started it starts it again")),
            Err(e) => log(format!("{program} (pid {pid}) wasn't ended: {e}")),
        }
        false
    }

    /// The notice about notification access was answered *Keep Windows notifications*: `[toasts]` off in the config
    /// (`enabled = false`, its settings kept). The reload that follows takes the feed down; the notice is over.
    fn keep_native_toasts(&mut self) {
        match config::set_in_table(&self.path, "toasts", "enabled", "false") {
            Ok(()) => {
                log("toasts off, as asked: banners stay with Windows (turn them on again in Settings > Notifications)");
                self.notices.clear("notification access");
                self.notices.clear("toasts");
            }
            Err(e) => log(format!("couldn't turn toasts off in the config: {e}")),
        }
    }

    /// What the tray's menu asked for. True to exit.
    fn handle_tray(&mut self) -> bool {
        let Some(commands) = self.tray.as_ref().map(Tray::take) else { return false };
        for c in commands {
            match c {
                tray::Command::Exit => return true,
                tray::Command::TogglePause => {
                    self.paused = !self.paused;
                    log(if self.paused { "paused from the tray" } else { "resumed from the tray" });
                    if self.paused { self.quiet() } else { self.resume() }
                }
                tray::Command::Microwave => crate::microwave::ask(if crate::microwave::out() { crate::microwave::Ask::Away } else { crate::microwave::Ask::Out }),
                tray::Command::AddTv => {
                    self.save_what_was_asked("TV", crate::tv::add_tv);
                }
                tray::Command::AddTwatchTv => {
                    self.save_what_was_asked("Twatch TV", crate::twatch::add_set);
                }
                tray::Command::PutBack(label) => {
                    self.save_what_was_asked("widgets", |config| {
                        config::put_back(config, &label);
                    });
                }
                tray::Command::Retry => {
                    log("Retry, from the tray: hooking Explorer again");
                    self.watchdog.retry();
                    crate::lastrun::benched(None);
                    if self.active() {
                        self.resume();
                    }
                }
                tray::Command::CheckUpdate => self.check_update(true),
                tray::Command::InstallUpdate(version) => self.install_update(&version),
                tray::Command::UpdateConsent(Some(yes)) => self.set_update_consent(yes),
                tray::Command::UpdateConsent(None) => log("update: the question was closed without an answer; nothing is checked, and it's asked again at the next start"),
                tray::Command::KeepNativeToasts => self.keep_native_toasts(),
                tray::Command::EndLeak(pid, always) => {
                    // The process it was about, if it's still there: its number alone could be another's by now.
                    let Some(program) = crate::procs::ours().into_iter().find(|p| p.pid == pid).map(|p| p.name) else { continue };
                    if always {
                        match config::set_top_level(&self.path, "restart_leaks", "true") {
                            Ok(()) => log("a part of PimpMyShell that holds far too much memory is restarted without asking from now on, as asked"),
                            Err(e) => log(format!("couldn't keep that in the config: {e}")),
                        }
                    }
                    self.notices.clear("leak");
                    if self.end_leak(pid, &program) {
                        return true;
                    }
                }
                tray::Command::StopConfirmingClicks => self.stop_confirming_clicks(),
                tray::Command::SaveReport => {
                    let config = self.path.clone();
                    std::thread::spawn(move || notices::save_report(&config));
                }
                tray::Command::RemoveToast(id) => {
                    if let Some(l) = self.toasts.as_ref().and_then(|f| f.listener.as_ref()) {
                        l.remove(id);
                    }
                }
            }
        }
        false
    }

    /// The TAP in explorer is build `theirs`, not ours: swap ours in (true: wait for it). After MAX_SWAPS tries,
    /// make do with theirs (false: go on applying), minus the toasts.
    fn swap_tap(&mut self, theirs: &str, ours: &str) -> bool {
        if self.swaps < MAX_SWAPS {
            if self.last_inject.is_some_and(|t| t.elapsed() < INJECT_BACKOFF) {
                return true;
            }
            self.swaps += 1;
            log(format!("Explorer has a TAP from another build ({theirs}; ours is {ours}): swapping ours in"));
            self.inject_tap(true);
            return true;
        }
        if !self.stale_tap {
            self.stale_tap = true;
            self.toasts_parked = false;
            if let Some(mut f) = self.toasts.take() {
                f.banners.restore();
            }
            log(format!("couldn't swap Explorer's TAP ({theirs}) for ours ({ours}): it gets the config, but toasts stay with Windows until Explorer restarts"));
        }
        false
    }

    /// The TAP's pipe is there, and it isn't Explorer serving it: another program has the name. Nothing's been sent to it
    /// and nothing it says is listened to (`connect` saw to that). A TAP of ours can't be reached while it's there, and
    /// putting another in wouldn't change that: so the taskbar's left alone, the banners go back to Windows, and if it's
    /// still there after a while we stop and say so, as for an Explorer that keeps crashing. Try again starts over.
    fn not_explorers(&mut self) {
        self.applied = None;
        self.note(format!("{}: nothing's sent to it, and the taskbar's left alone ({})", crate::NOT_OURS, pms_tap::ipc::pipe_name()));
        if self.impostor_since.get_or_insert_with(Instant::now).elapsed() >= IMPOSTOR_AFTER {
            self.impostor_since = None;
            let why = self.watchdog.bench(crate::watchdog::Why::of(says::IMPOSTOR, &[]), Kind::Trouble);
            self.bench(why);
        }
    }

    /// The TAP's pipe is an Explorer's that isn't the taskbar's: one going away, most likely, its taskbar gone first and its TAP
    /// still serving. Nothing's sent to it, and it's no impostor: we wait for it to go. If it takes a long time (a shell extension
    /// holding it up, say), its TAP's asked to let go of the pipe's name, so that the taskbar's can have it.
    fn between_explorers(&mut self) {
        self.applied = None;
        self.note("the TAP's pipe is still an Explorer's that isn't the taskbar's: waiting for it to go".into());
        if self.between_since.get_or_insert_with(Instant::now).elapsed() >= BETWEEN_AFTER {
            self.between_since = None;
            match crate::let_go_of_old_tap() {
                Ok(r) => log(format!("an old Explorer's TAP held the pipe for {} s; asked it to let go: {r}", BETWEEN_AFTER.as_secs())),
                Err(e) => log(format!("an old Explorer's TAP held the pipe for {} s, and couldn't be asked to let go: {e}", BETWEEN_AFTER.as_secs())),
            }
        }
    }

    /// Make sure a TAP is there and shows our config.
    fn ensure(&mut self) {
        let status = send("status");
        if !matches!(&status, Err(e) if crate::not_ours(e)) {
            self.impostor_since = None;
        }
        if !matches!(&status, Err(e) if crate::between(e)) {
            self.between_since = None;
        }
        let status = match status {
            Ok(s) if s.starts_with("error") => return self.fail(s),
            Ok(s) => s,
            Err(e) if crate::not_ours(&e) => return self.not_explorers(),
            Err(e) if crate::between(&e) => return self.between_explorers(),
            Err(e) if crate::no_tap(&e) => return self.inject(),
            // Someone else (REPL, layout watch) holds the pipe; not the TAP's fault.
            Err(e) if crate::busy(&e) => return self.note("the TAP's pipe is busy with another client".into()),
            Err(e) => return self.fail(e),
        };
        self.failures = 0;
        self.watch_explorer();
        // After an update explorer still has the TAP it loaded before, which may not speak our protocol (toasts
        // would fail while native banners are off): swap ours in.
        if let Some(ours) = self.tap_build.clone() {
            let theirs = field(&status, "build").unwrap_or("none (older)").to_string();
            if theirs != ours {
                if self.swap_tap(&theirs, &ours) {
                    return;
                }
            } else {
                self.swaps = 0;
                if std::mem::take(&mut self.stale_tap) {
                    // Ours at last (explorer restarted): toasts again, from the next apply.
                    self.toasts_parked = true;
                }
            }
        }
        // What the pointer rests on has changed since we last asked, and the event that says so didn't get here.
        if let Some(seq) = field(&status, "looking").and_then(|s| s.parse::<u64>().ok())
            && self.looking_seq != Some(seq)
        {
            self.looking_changed = true;
        }
        // Every card clicked or swiped away (or gone with a reset): the deck empties once their clicks are in.
        if let Some(f) = self.toasts.as_mut().filter(|f| !f.deck.is_empty() && field(&status, "toast") == Some("hidden")) {
            f.tap_empty = true;
        }
        // The screen too: a taskbar found to be the primary's after all (a screen plugged in, say) is applied to again.
        let key = format!("tap={} taskbar={} screen={}", field(&status, "tap").unwrap_or("?"), field(&status, "taskbar").unwrap_or("none"), field(&status, "screen").unwrap_or("?"));
        if field(&status, "taskbar") == Some("none") {
            self.applied = None;
            return self.note("the TAP is up, but the taskbar isn't there yet".into());
        }
        let want = |b: bool| if b { "on" } else { "off" };
        let drifted = field(&status, "backdrop") != Some(want(self.config.backdrop.is_some()))
            || field(&status, "alert") != Some(want(self.alert_shown))
            // The sampler's count, not the config's: `per_gpu` makes a meter per GPU with dedicated memory, or none.
            || field(&status, "meters") != Some(&self.sampler.len().to_string())
            // A TAP that took it all down by itself, after hearing nothing from us for a while (one from before says nothing of it).
            || field(&status, "dressed") == Some("no");
        if self.applied.as_deref() == Some(key.as_str()) && !drifted {
            return;
        }
        if Instant::now() < self.retry_apply {
            return;
        }
        if self.applied.as_deref() == Some(key.as_str()) {
            log(format!("the taskbar no longer matches the config ({status}): applying it again"));
        }
        self.apply(key);
    }

    /// Tells the TAP the language to say things in. One from before there was a `lang` doesn't know it, and says them in English:
    /// that's no reason not to apply the rest.
    fn tell_language(&self) {
        match send(&format!("lang {}", crate::lang::language().code)) {
            Ok(said) if said.starts_with("error") => log(format!("the TAP stays in English: {said}")),
            Ok(_) => {}
            Err(e) => log(format!("couldn't tell the TAP the language: {e}")),
        }
    }

    fn apply(&mut self, key: String) {
        self.tell_language();
        self.light = self.wants_light();
        self.fps = self.wanted_fps();
        let mut cmds = taskbar_commands(&self.config, self.light, self.fps);
        self.strip.clear();
        self.stop_looking();
        if !self.sampler.is_empty() {
            self.strip = self.sampler.define(&self.config.meter_height, &self.config.bar_height, self.config.mic_position(), self.config.meter_top_users);
            cmds.extend(self.strip.iter().cloned());
        }
        for cmd in &cmds {
            let r = send(cmd);
            if let Some(e) = match &r {
                Ok(s) if s.starts_with("error") => Some(s.clone()),
                Ok(_) => None,
                Err(e) => Some(e.clone()),
            } {
                self.applied = None;
                self.retry_apply = Instant::now() + APPLY_BACKOFF;
                let what = if cmd.starts_with("meters") { says::FAILED_METERS } else { says::FAILED_TASKBAR };
                self.failed(what, &e);
                return self.note(format!("applying the config: `{cmd}`: {e}"));
            }
        }
        self.mic_state = None;
        self.sent_muted = None;
        self.sent_level = -1.0;
        self.sent_tide = -1.0;
        self.alert_shown = false;
        self.stuck = false;
        if let Some(f) = self.toasts.as_mut() {
            // The reset took the cards down.
            f.showing_until = None;
            f.deck.clear();
            f.tap_empty = false;
        }
        log(format!("applied config to {key}"));
        self.last_note.clear();
        self.applied = Some(key);
        self.meter_failures = 0;
        self.unhooked_since = None;
        if !self.stale_tap && std::mem::take(&mut self.toasts_parked) {
            self.toasts = toast_feed(&self.config);
            if self.toasts.is_some() {
                log("the taskbar is ours again: toasts go back to it");
            }
        }
        self.sync_mic();
    }

    /// While the taskbar goes without our config for longer than TOAST_GRACE, its toasts couldn't be shown: give
    /// the banners back to Windows until it has it again (`apply` takes them back).
    fn park_toasts_if_unhooked(&mut self) {
        if self.applied.is_some() {
            self.unhooked_since = None;
            return;
        }
        let since = *self.unhooked_since.get_or_insert_with(Instant::now);
        if since.elapsed() >= TOAST_GRACE
            && let Some(mut f) = self.toasts.take()
        {
            f.banners.restore();
            self.toasts_parked = true;
            log("the taskbar isn't ours yet: banners are back with Windows until it is");
        }
    }

    /// Whether the light look is wanted now.
    fn wants_light(&self) -> bool {
        match self.config.theme.as_str() {
            "light" => true,
            "dark" => false,
            _ => shell_light(),
        }
    }

    /// The animations' frame-rate cap now: `max_fps` (none unless set), or on battery power `battery_fps` (30 unless
    /// set) if that's lower. 0 = none.
    fn wanted_fps(&self) -> u32 {
        let always = self.config.max_fps.unwrap_or(0);
        if !on_battery() {
            return always;
        }
        match (always, self.config.battery_fps.unwrap_or(BATTERY_FPS)) {
            (0, b) | (b, 0) => b,
            (a, b) => a.min(b),
        }
    }

    /// Follow the power going from the wall to the battery and back (checked once a second), and a changed cap in
    /// the config. The cap applies to animations started after it, so a showing alert starts over with it.
    fn follow_power(&mut self) {
        let fps = self.wanted_fps();
        if self.applied.is_none() || fps == self.fps {
            return;
        }
        self.fps = fps;
        let mut cmds = vec![format!("pace {fps}")];
        if self.mic_state.is_some() {
            cmds.extend(["alert off".to_string(), "meters mic off".to_string()]);
            self.mic_state = None;
            self.sent_muted = None;
            self.sent_level = -1.0;
            self.sent_tide = -1.0;
        }
        let batch = std::iter::once("batch".to_string()).chain(cmds.iter().map(|c| crate::quote(c))).collect::<Vec<_>>().join(" ");
        match send(&batch) {
            Ok(_) => {
                log(format!("animations at {}", if fps == 0 { "the display's full rate".to_string() } else { format!("{fps} fps") }));
                self.sync_mic();
            }
            Err(e) => self.note(format!("frame rate: {e}")),
        }
    }

    /// Follow Windows switching between light and dark (checked once a second).
    fn follow_theme(&mut self) {
        let light = self.wants_light();
        if self.applied.is_none() || light == self.light {
            return;
        }
        self.light = light;
        let mut cmds = vec![format!("theme {}", if light { "light" } else { "dark" })];
        cmds.extend(self.config.backdrop.iter().flat_map(|b| b.look(light)));
        let batch = std::iter::once("batch".to_string()).chain(cmds.iter().map(|c| crate::quote(c))).collect::<Vec<_>>().join(" ");
        match send(&batch) {
            Ok(_) => log(format!("switched to the {} look", if light { "light" } else { "dark" })),
            Err(e) => self.note(format!("theme switch: {e}")),
        }
    }

    /// `tick`: the once-a-second wake, when a watch that isn't open yet is tried again, and an unwatched store read.
    fn update_mic(&mut self, tick: bool) {
        if self.config.hotmic().is_none() {
            // Nobody's watching for it: nothing's read, and what was is forgotten, so that turning it on reads afresh.
            self.mic_stale = true;
            if !self.hot.is_empty() || !self.mic_closed.is_empty() {
                (self.hot, self.hot_since, self.settle_early) = (Vec::new(), None, false);
                self.mic_closed.clear();
            }
            return;
        }
        if self.mic.is_none() && (tick || !self.mic_unopened_said) {
            match MicWatch::new() {
                Ok(m) => {
                    if self.mic_unopened_said {
                        log("mic watch: the consent store's there now");
                    }
                    (self.mic, self.mic_stale) = (Some(m), true);
                }
                Err(e) if !self.mic_unopened_said => {
                    log(format!("mic watch: {e}; trying again once a second"));
                    self.mic_unopened_said = true;
                }
                Err(_) => {}
            }
        }
        // The consent store when it's changed, and Windows' audio sessions once a second (hotmic.rs says why both).
        let consent_due = self.mic_stale || (self.mic_unwatched && tick);
        if !(consent_due || tick) {
            return self.sync_mic();
        }
        if consent_due {
            self.mic_stale = false;
            if let Some(mic) = &self.mic {
                let (hot, armed) = mic.poll();
                (self.consent_hot, self.mic_unwatched) = (hot, !armed);
            }
        }
        let mut hot = self.consent_hot.clone();
        for app in hotmic::capturing() {
            if !hot.contains(&app) {
                hot.push(app);
            }
        }
        // In one order whatever order they're found in, so that only a change of who is one.
        hot.sort();
        let ignore: Vec<String> = self.config.hotmic().iter().flat_map(|h| &h.ignore).map(|s| s.to_lowercase()).collect();
        hot.retain(|app| !ignore.iter().any(|i| app.to_lowercase().contains(i)));
        if hot != self.hot {
            for key in &hot {
                if !self.app_names.contains_key(key) {
                    self.app_names.insert(key.clone(), hotmic::display_name(key));
                }
            }
            let now = Instant::now();
            // A new app listening gets the whole taskbar's warning again; one coming back within `CLOSED_FOR` (OBS
            // restarting, say) just rejoins the label.
            let fresh = hot.iter().any(|k| !self.hot.contains(k) && !self.mic_closed.iter().any(|(c, _)| c == k));
            // Apps that let go stay in the label a while, "(stopped N sec. ago)"; one letting go while the whole
            // taskbar warns settles it into the label at once.
            let broad = self.mic_state.as_ref().is_some_and(|(_, local)| !local);
            for key in self.hot.iter().filter(|k| !hot.contains(k)) {
                self.mic_closed.retain(|(k, _)| k != key);
                self.mic_closed.push((key.clone(), now));
                self.settle_early |= broad;
            }
            self.mic_closed.retain(|(k, _)| !hot.contains(k));
            if fresh {
                self.hot_since = Some(now);
                self.settle_early = false;
            }
            self.hot = hot;
            log(match self.mic_names() {
                None => "mic released".to_string(),
                Some(names) => format!("mic in use by {names}"),
            });
        }
        self.sync_mic();
    }

    /// The label: the apps holding the mic by friendly name (deduplicated), then the ones that let
    /// go within `CLOSED_FOR`, "OBS Studio (stopped 3 sec. ago)".
    fn mic_names(&self) -> Option<String> {
        let name = |key: &String| self.app_names.get(key).map_or(hotmic::friendly(key), String::as_str).to_string();
        let mut names: Vec<String> = Vec::new();
        for key in &self.hot {
            let n = name(key);
            if !names.contains(&n) {
                names.push(n);
            }
        }
        for (key, at) in self.mic_closed.iter().rev().filter(|(_, at)| at.elapsed() < CLOSED_FOR) {
            let n = name(key);
            if !names.iter().any(|m| m == &n || m.starts_with(&format!("{n} ("))) {
                names.push(format!("{n} (stopped {} sec. ago)", at.elapsed().as_secs()));
            }
        }
        (!names.is_empty()).then(|| names.join(", "))
    }

    /// When the mic display next needs updating: the broad warning settling into the local one,
    /// or the next tick of a "stopped N sec. ago" count.
    fn mic_settles_at(&self) -> Option<Instant> {
        let h = self.config.hotmic()?;
        let settle = self.hot_since.map(|t| t + Duration::from_millis(h.broad_ms as u64)).filter(|_| self.mic_state.as_ref().is_some_and(|(_, local)| !local));
        let tick = self.mic_closed.iter().map(|(_, at)| {
            let next = at.elapsed().as_secs() + 1;
            *at + Duration::from_secs(next)
        });
        settle.into_iter().chain(tick).min()
    }

    /// Bring the TAP's mic label and alert in line with who holds the mic: broad warning first,
    /// the local one after `broad_ms`, both gone when released.
    fn sync_mic(&mut self) {
        let Some(h) = self.config.hotmic().cloned() else { return };
        if self.applied.is_none() {
            return;
        }
        // "stopped" entries expire; with none left and nothing holding the mic, it's over.
        self.mic_closed.retain(|(_, at)| at.elapsed() < CLOSED_FOR);
        if self.hot.is_empty() && self.mic_closed.is_empty() {
            self.hot_since = None;
            self.settle_early = false;
        }
        let settled = |since: Instant| since.elapsed() >= Duration::from_millis(h.broad_ms as u64) || self.settle_early;
        let want = self.mic_names().zip(self.hot_since).map(|(names, since)| (names, settled(since)));
        if want == self.mic_state {
            return;
        }
        let mut cmds = Vec::new();
        match (&want, &self.mic_state) {
            (None, _) => cmds.extend(["alert off".to_string(), "meters mic off".to_string()]),
            (Some((names, local)), have) => {
                if have.as_ref().map(|h| &h.0) != Some(names) {
                    cmds.push(format!("meters mic {}", crate::quote(names)));
                }
                // Showing nothing yet, or settled in the label when a new app wants the whole taskbar again.
                if have.as_ref().is_none_or(|h| h.1 && !*local) {
                    cmds.push(h.command());
                }
                if *local && !have.as_ref().is_some_and(|h| h.1) {
                    cmds.push("alert local".into());
                }
            }
        }
        for cmd in &cmds {
            match send(cmd) {
                Ok(r) if !r.starts_with("error") => {}
                Ok(e) | Err(e) => return self.note(format!("`{cmd}`: {e}")),
            }
        }
        self.alert_shown = want.is_some();
        self.mic_state = want;
    }

    /// While the mic is hot: feed its loudness to the alert flicker (about 15 times a second) and
    /// its mute state to the label.
    fn pump_mic_level(&mut self) {
        if self.mic_state.is_none() {
            self.mic_level = None;
            return;
        }
        let now = Instant::now();
        if now < self.next_level {
            return;
        }
        self.next_level = now + LEVEL_EVERY;
        if self.mic_level.is_none() {
            match hotmic::MicLevel::open() {
                Ok(m) => self.mic_level = Some(m),
                Err(e) => return self.note(format!("mic level: {e}")),
            }
        }
        let Some(m) = &self.mic_level else { return };
        let muted = m.muted();
        // Peak amplitude to something closer to loudness, quantized so near-silence stays still.
        let peak = if muted { 0.0 } else { m.level() };
        let level = ((peak.sqrt() * 1.3).min(1.0) * 50.0).round() / 50.0;
        // The tide: decibels, -60 dB at the bottom to 0 dB full, so near-silence still shows.
        let tide = if peak <= 0.0 { 0.0 } else { (((20.0 * peak.log10() + 60.0) / 60.0).clamp(0.0, 1.0) * 50.0).round() / 50.0 };
        let mut cmds = Vec::new();
        if self.sent_muted != Some(muted) {
            cmds.push(format!("alert muted {}", muted as u8));
            cmds.push(format!("meters micmute {}", muted as u8));
        }
        if (level - self.sent_level).abs() > 0.001 || (tide - self.sent_tide).abs() > 0.001 {
            cmds.push(format!("alert level {level} {tide}"));
        }
        if cmds.is_empty() {
            return;
        }
        let batch = std::iter::once("batch".to_string()).chain(cmds.iter().map(|c| crate::quote(c))).collect::<Vec<_>>().join(" ");
        if send(&batch).is_ok() {
            (self.sent_muted, self.sent_level, self.sent_tide) = (Some(muted), level, tide);
        }
    }

    fn pump_toasts(&mut self) {
        let (Some(cfg), Some(f)) = (self.config.toasts(), self.toasts.as_mut()) else { return };
        let now = Instant::now();
        match f.given_back_until {
            Some(until) if now < until => return,
            Some(_) => {
                log("trying toasts on the taskbar again");
                f.given_back_until = None;
                f.next_listen = now;
            }
            None => {}
        }
        if f.listener.is_none() && now >= f.next_listen {
            f.listen(cfg, &mut self.notices, now);
        }
        // Apps that haven't notified yet: banners off ahead of their first toast.
        if !f.is_listening() {
        } else if let Some(rx) = &f.scan {
            match rx.try_recv() {
                Ok(list) => {
                    f.banners.suppress_ahead(&list, |aumid| cfg.ignores("", aumid));
                    f.scan = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => f.scan = None,
            }
        } else if now >= f.next_scan {
            f.next_scan = now + NOTIFIER_SCAN;
            f.scan = Some(scan_notifiers());
        }
        if let Some(listener) = f.listener.as_mut().filter(|_| now >= f.next_poll) {
            listener.ask();
            f.next_poll = now + toast_poll(listener.held());
        }
        while let Some(heard) = f.listener.as_mut().and_then(|l| l.next()) {
            match heard {
                Heard::Up => f.listening(cfg, &mut self.notices, now),
                Heard::Late => f.unanswered(&mut self.notices),
                Heard::Failed { why, allowed } if !f.is_listening() => f.not_listening(&why, allowed, &mut self.notices, now),
                Heard::Center(..) => {}
                Heard::New(new) => {
                    for n in new {
                        if cfg.ignores(&n.app, &n.aumid) || f.banners.user_silenced(&n.aumid) {
                            continue;
                        }
                        let native = !f.banners.is_managed(&n.aumid);
                        f.banners.suppress(&n.aumid);
                        if native {
                            log(format!("first toast from {} shown by Windows; its next ones come to the taskbar", n.app));
                        } else if !toasts::windows_accepts_toasts() {
                            log(format!("toast from {} held back by Windows (do not disturb or full screen)", n.app));
                        } else {
                            // The app alone: a toast's words are often someone's name, and logs get sent to people. One that
                            // joins another waiting from its app isn't said: in a flood, that'd be a line for each of them.
                            let app = n.app.clone();
                            if f.queue_up(n) {
                                log(format!("toast from {app}"));
                            }
                        }
                    }
                    // A card with no time limit whose notification is gone (a call that ended) goes too.
                    let taken_back: Vec<u32> = f.deck.iter().filter(|n| n.sticky && !f.listener.as_ref().is_some_and(|l| l.holds(n.id))).map(|n| n.id).collect();
                    for id in taken_back {
                        if let Some(app) = f.withdraw(id, cfg, now) {
                            log(format!("toast from {app} withdrawn by the app"));
                        }
                    }
                }
                Heard::Failed { why, allowed } => {
                    log(format!("reading notifications: {why}"));
                    if !allowed {
                        f.deafen(&mut self.notices, now);
                    }
                }
            }
        }
        // Clicks and swipes on the cards (`<id> open|action <i>|close|swipe`): activate like Windows would, off the
        // loop (an app may take a while to start). The TAP has already taken the card away.
        if f.tap_empty || (f.wants_events(now) && now >= f.next_events) {
            f.next_events = now + EVENT_POLL;
            let front = f.deck.last().map(|n| n.id);
            let events = send("toast events").unwrap_or_default();
            for ev in events.lines() {
                let Some((id, what)) = ev.split_once(' ') else { continue };
                match what {
                    // A card asking stays until it's answered, as long as that takes.
                    "asking" => {
                        let asking = id.parse().ok();
                        if let Some(n) = f.deck.iter_mut().find(|n| Some(n.id) == asking) {
                            n.sticky = true;
                        }
                        if front == asking {
                            f.showing_until = None;
                        }
                        continue;
                    }
                    "quiet" => {
                        tray::queue(tray::Command::StopConfirmingClicks);
                        continue;
                    }
                    _ => {}
                }
                let Some(t) = id.parse().ok().and_then(|id| f.take(id)) else { continue };
                // One of our own: a click explains (the explanation waits for its answer, so off the loop).
                if Notices::is_ours(t.id) {
                    match self.notices.by_card(t.id).filter(|_| what == "open") {
                        Some(Notice { opens: Some(target), .. }) if target == notices::NOVIDEO_OPEN => crate::novideo::open("from its notice"),
                        Some(Notice { opens: Some(target), .. }) if target == notices::MICROWAVE_OPEN => crate::microwave::ask(crate::microwave::Ask::Empty),
                        Some(Notice { opens: Some(target), .. }) if target == notices::UPGRAYEDD_OPEN => {
                            // The tray's the one that asks.
                            if self.tray.is_some() {
                                tray::ask_to_install();
                            }
                        }
                        Some(Notice { opens: Some(target), .. }) => {
                            if let Err(e) = crate::toasts::open(target) {
                                log(format!("notice: couldn't open its link: {e}"));
                            }
                        }
                        Some(n) => {
                            let n = n.clone();
                            if !n.unlogged() {
                                log(format!("notice {} clicked: explaining", n.key));
                            }
                            std::thread::spawn(move || {
                                let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                                notices::explain(&n);
                            });
                        }
                        None if self.notices.by_card(t.id).is_some_and(Notice::unlogged) => {}
                        // By its key: its title can be somebody's name (a favorite that's live).
                        None => log(format!("notice {} dismissed", self.notices.by_card(t.id).map_or("that's gone", |n| n.key))),
                    }
                    continue;
                }
                let picked = match what.split_once(' ') {
                    _ if what == "open" => Some((t.launch.0.clone(), t.launch.1)),
                    Some(("action", i)) => i.parse::<usize>().ok().and_then(|i| t.actions.get(i)).map(|a| (a.args.clone(), a.kind)),
                    _ => None,
                };
                let Some((args, kind)) = picked else {
                    let how = if what == "swipe" { "swiped away" } else { "closed" };
                    log(format!("toast from {} {how}; it stays in the notification center", t.app));
                    continue;
                };
                // On a card, that's been asked and answered by now.
                let confirm = cfg.confirm_clicks == "window";
                if let Some(l) = f.listener.as_ref().filter(|_| !confirm) {
                    l.remove(t.id);
                }
                std::thread::spawn(move || {
                    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
                    if confirm {
                        if let Some(plan) = toasts::plan(&t, &args, kind) {
                            let answer = tray::ask_click(&plan.about, &plan.question, &plan.rows);
                            if answer.quiet {
                                tray::queue(tray::Command::StopConfirmingClicks);
                            }
                            if !answer.yes {
                                log(format!("toast from {} not opened (you said no); it stays in the notification center", t.app));
                                return;
                            }
                        }
                        tray::queue(tray::Command::RemoveToast(t.id));
                    }
                    match toasts::activate(&t, &args, kind) {
                        Ok(how) => log(format!("toast click: {how}")),
                        Err(e) => log(format!("toast click on {}: {e}", t.app)),
                    }
                });
            }
            if std::mem::take(&mut f.tap_empty) {
                // The TAP shows none (all clicked away, or a reset): neither do we.
                f.showing_until = None;
                for n in std::mem::take(&mut f.deck) {
                    f.gone.push_back((n, now));
                }
            } else if f.deck.last().map(|n| n.id) != front {
                // The front card was clicked or swiped away: the next one has come forward, and counts down.
                f.showing_until = None;
                if let Some(n) = f.deck.last() {
                    let ms = front_ms(cfg, n, f.deck.len());
                    match send(&format!("toast front id={} ms={ms}", n.id)) {
                        Ok(r) if !r.starts_with("error") => f.showing_until = time_up(now, ms),
                        Ok(e) | Err(e) => log(format!("toast front: {e}")),
                    }
                }
            }
        }
        f.gone.retain(|(_, at)| now.duration_since(*at) < LATE_CLICKS);
        // The front card's time is up: it goes, and the one behind it comes forward.
        if f.showing_until.is_some_and(|t| now >= t) {
            f.showing_until = None;
            if let Some(n) = f.deck.pop() {
                let next = f.deck.last().map(|m| front_ms(cfg, m, f.deck.len()));
                let cmd = format!("toast drop id={}{}", n.id, next.map(|ms| format!(" ms={ms}")).unwrap_or_default());
                if let Err(e) = send(&cmd) {
                    log(format!("toast drop: {e}"));
                }
                f.showing_until = next.and_then(|ms| time_up(now, ms));
                f.gone.push_back((n, now));
            }
        }
        if self.applied.is_none() {
            return;
        }
        // Our own notices that are due, unless Windows holds toasts back (do not disturb, full screen, ...): then
        // they wait.
        if self.notices.any_due(now) && toasts::windows_accepts_toasts() {
            let logo = tray::logo_file().ok();
            for (id, n) in self.notices.due(now) {
                // What it's about, and not what it says: a favorite going live is news with a name in it, which the logs leave out.
                if !n.unlogged() {
                    log(format!("notice: {}", n.key));
                }
                // What PTV tells you has PTV's logo on it.
                let logo = if n.ptv {
                    tray::ptv_logo_file().ok().or_else(|| logo.clone())
                } else if n.pimpbox() {
                    // And what the PIMPBOX tells you, its mark.
                    crate::cartridges::logo_file().ok().or_else(|| logo.clone())
                } else {
                    logo.clone()
                };
                f.queue.push_back(notice_card(id, &n, logo));
            }
        }
        // The sample cards that were asked for (the settings' Test buttons): now, whatever Windows holds back, as somebody's
        // waiting to see them.
        for kind in std::mem::take(&mut self.samples) {
            log(format!("a sample card, as asked: {}", kind.name()));
            let ours = || tray::logo_file().ok();
            let logo = if kind.ptv() { tray::ptv_logo_file().ok().or_else(ours) } else { ours() };
            f.queue.push_back(Incoming::sample(kind, logo));
        }
        // New toasts go on top, in front of the ones still showing: as each may come (`may_come`), the rest waiting their turn.
        let mut refused = None;
        let mut later = VecDeque::new();
        f.last_card.retain(|_, at| now.duration_since(*at) < APP_GAP);
        while let Some(n) = f.queue.pop_front() {
            if !f.may_come(&n, now) {
                later.push_back(n);
                continue;
            }
            let ms = front_ms(cfg, &n, 1);
            let asks = if cfg.confirm_clicks == "card" && !Notices::is_ours(n.id) { n.asks() } else { Vec::new() };
            let style = card_style(cfg, &n);
            // A window on space is made of pictures, which the TAP shows from the data folder.
            if style.starts_with("ptv-") {
                tray::ptv_art();
            }
            let sky = if style.starts_with("ptv-") { crate::studio::sky_now() } else { None };
            // And the stars that are up there, after the planets: the real ones, in place of the card's own.
            let sky = sky.map(|planets| {
                let stars = crate::studio::stars_now().unwrap_or_default();
                // Not when it's going over somebody's house (`Notice::unlogged`).
                if n.scene != Some(Sample::Over.style()) {
                    log(format!("PTV's card: in the sky under the station, {} and {} stars", if planets.is_empty() { "no planet" } else { planets.as_str() }, stars.split(',').filter(|s| !s.is_empty()).count()));
                }
                [planets, stars].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(",")
            });
            match send(&n.command(ms, style, cfg.rings(), sky.as_deref(), &asks)) {
                Ok(r) if !r.starts_with("error") => {
                    if n.more > 0 {
                        log(format!("toast from {}, standing for {} more", n.app, n.more));
                    }
                    f.last_card.insert(n.aumid.clone(), now);
                    f.last_any = Some(now);
                    f.shown(&mut self.notices);
                    f.showing_until = time_up(now, ms);
                    // A card with the same id (a notice come again) is replaced: in front now.
                    f.deck.retain(|d| d.id != n.id);
                    f.deck.push(n);
                    if f.deck.len() > DECK_MAX {
                        // The oldest, sparing what waits for an answer.
                        let old = f.deck.remove(f.deck.iter().position(|d| !d.sticky).unwrap_or(0));
                        if let Err(e) = send(&format!("toast drop id={}", old.id)) {
                            log(format!("toast drop: {e}"));
                        }
                        f.gone.push_back((old, now));
                    }
                }
                Ok(e) => {
                    log(format!("showing toast from {}: {e}", n.app));
                    if f.refused() {
                        refused = Some(e);
                        break;
                    }
                }
                Err(e) => log(format!("showing toast from {}: {e}", n.app)),
            }
        }
        // What waits goes back in front of anything left after a refusal, in the order it came.
        later.append(&mut f.queue);
        f.queue = later;
        if let Some(e) = refused {
            let around: Vec<&str> = self.taskbar_software.iter().map(|k| k.name).collect();
            f.give_back(&e, &around, &mut self.notices, now);
        }
    }

    /// Asks the TAP what the pointer's resting on, if it has said that's changed, and starts, answers or stops looking at it.
    fn follow_looking(&mut self) {
        if !std::mem::take(&mut self.looking_changed) || self.applied.is_none() {
            return;
        }
        let said = match send("looking") {
            Ok(said) => said,
            Err(e) => return self.note(format!("asking the TAP what's hovered: {e}")),
        };
        let Some((seq, target)) = crate::tops::parse_looking(&said) else {
            return self.note(format!("asking the TAP what's hovered: {said}"));
        };
        self.looking_seq = Some(seq);
        // Nothing for a meter that isn't a built-in one, nor with the setting off.
        let target = target.filter(|t| self.config.meter_top_users && self.sampler.part(t.meter, t.bar, t.device).is_some());
        let now = Instant::now();
        match self.tops.schedule.told(target, now) {
            crate::tops::Act::Nothing => {}
            crate::tops::Act::Stop => self.stop_looking(),
            crate::tops::Act::Start => {
                // A GPU's counters are kept by process from now on; nothing else's needs to be.
                let gpu = target.and_then(|t| self.sampler.part(t.meter, t.bar, t.device)).is_some_and(|p| matches!(p, crate::tops::Part::Gpu { .. }));
                self.sampler.keep_engine_users(gpu);
            }
            crate::tops::Act::Answer => {
                if let Some(t) = target
                    && let Some(part) = self.sampler.part(t.meter, t.bar, t.device)
                    && let Some(answer) = self.tops.answer_for(part, &self.sampler.context())
                {
                    let line = crate::tops::line(t.seq, &answer);
                    if let Err(e) = send(&line) {
                        self.note(format!("who's using it: {e}"));
                    }
                }
            }
        }
    }

    /// Nobody's looking at a meter any more: whatever was kept for it goes.
    fn stop_looking(&mut self) {
        self.tops.stop();
        self.sampler.keep_engine_users(false);
    }

    /// Sample whichever meter groups are due and push them, with who's using what if someone's looking and that's due.
    fn push_meters(&mut self) {
        let mut lines = self.sampler.sample_due(Instant::now());
        if self.applied.is_none() {
            return;
        }
        if let Some(t) = self.tops.schedule.target() {
            let now = Instant::now();
            if self.tops.schedule.due(now, self.sampler.pushed(t.meter)) {
                let answer = self.sampler.part(t.meter, t.bar, t.device).and_then(|part| self.tops.look(part, &self.sampler.context()));
                self.tops.schedule.looked(now, answer.is_some());
                // How long a look took, and never what it saw.
                if crate::trace() {
                    crate::log(format!("trace: who's using meter {}: a look in {:.2}ms", t.meter, now.elapsed().as_secs_f64() * 1000.0));
                }
                lines.extend(answer.map(|a| crate::tops::line(t.seq, &a)));
            }
        }
        if lines.is_empty() {
            return;
        }
        // All of this tick's updates in one request: one UI-thread job, one layout pass.
        let batch = std::iter::once("batch".to_string()).chain(lines.iter().map(|l| crate::quote(l))).collect::<Vec<_>>().join(" ");
        let t0 = Instant::now();
        let r = send(&batch);
        if crate::trace() {
            crate::log(format!("trace: {:.1}ms for {} update(s)", t0.elapsed().as_secs_f64() * 1000.0, lines.len()));
        }
        match r {
            Ok(r) if r.lines().any(|l| l.starts_with("error")) => {
                self.note(format!("meters push: {r}"));
                self.failed(says::FAILED_AGAIN, &r);
                self.applied = None;
            }
            Ok(_) => self.meter_failures = 0,
            Err(e) => self.note(format!("meters push: {e}")),
        }
    }
}

/// The run marker says this run stopped as it should once `run` returns, whichever way it does. (A panic of the main thread
/// doesn't return: crash.rs ends the process at once.)
struct Marked;

impl Drop for Marked {
    fn drop(&mut self) {
        crate::lastrun::stopped();
    }
}

/// How long the loop waits for `left`, in the whole milliseconds the wait takes: rounded up, as rounding down would wake it
/// early and, under a millisecond from a deadline, have it spin until then.
fn wait_ms(left: Duration) -> u32 {
    // Never INFINITE, which is u32::MAX.
    u32::try_from(left.as_micros().div_ceil(1000)).unwrap_or(u32::MAX - 1).min(u32::MAX - 1)
}

/// What `run` says when there's one already.
pub const ALREADY: &str = "a PimpMyShell daemon is already running (`pms daemon stop` stops it)";

pub fn run(path: &Path) -> Result<(), String> {
    pms_tap::logfile::move_old();
    crate::studio::move_old();
    pms_draw::host(pms_draw::Host { log: |msg| log(msg), shaders: crate::studio::shaders() });
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    config::running_with(&path);
    crate::wads::move_old();
    match config::adopt_layers(&path) {
        Ok(true) => log(format!("{0} now holds only your changes; the whole file is in {0}.full.bak", path.display())),
        Ok(false) => {}
        Err(e) => log(format!("couldn't trim the config to your changes, so it stays as it is: {e}")),
    }
    // A config that doesn't load doesn't stop us: a stock taskbar (an empty config) meanwhile, a notice saying what's
    // wrong, and the next save that loads takes over.
    let loaded = |p: &Path| config::load(p).and_then(|c| Sampler::new(&c).map(|s| (c, s)));
    let (config, sampler, broken, stand_in) = match loaded(&path) {
        Ok((c, s)) => {
            config::remember_good(&path);
            note_ignored(&path, &c);
            (c, s, None, false)
        }
        Err(e) => match config::last_good(&path).and_then(|good| loaded(&good).ok()) {
            Some((c, s)) => {
                log(format!("{e}: starting with the last config that loaded"));
                (c, s, Some(e), false)
            }
            None => {
                log(format!("{e}: using the standard taskbar until the config loads"));
                let empty = config::stand_in(&path)?;
                let sampler = Sampler::new(&empty)?;
                (empty, sampler, Some(e), true)
            }
        },
    };

    let instance = unsafe { CreateMutexW(None, false, INSTANCE_MUTEX) }.map_err(|e| e.to_string())?;
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Err(ALREADY.into());
    }
    if broken.is_none() {
        // The settings may have been changed while no daemon ran.
        crate::shop::shelf::hand_in_whats_gone(&config);
    }
    // From here on this run is the one the marker's about; it's written as over when `run` returns, however it does.
    let incident = crate::lastrun::begin();
    let _marker = Marked;
    let stop = unsafe { CreateEventW(None, true, false, STOP_EVENT) }.map_err(|e| e.to_string())?;
    STOP.store(stop.0, Ordering::Release);
    // What asks for a sample card (`sample_card`): each event unsets itself as the loop wakes for it.
    let samples: Vec<(Sample, HANDLE)> = Sample::ALL
        .into_iter()
        .filter_map(|kind| match unsafe { CreateEventW(None, false, false, &sample_event(kind)) } {
            Ok(event) => Some((kind, event)),
            Err(e) => {
                log(format!("no sample cards of the kind {}: {e}", kind.name()));
                None
            }
        })
        .collect();
    // What the TAP sets when the pointer has rested on a meter, or left it. One that was there before we made it is somebody
    // else's, and isn't listened to: the TAP's status says the same once a second.
    let looking = match unsafe { CreateEventW(None, false, false, LOOKING_EVENT) } {
        Ok(event) if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS => {
            log("the meters' hover event was there before the daemon made it: the TAP's status says when a meter's hovered instead");
            unsafe { CloseHandle(event) }.ok();
            None
        }
        Ok(event) => Some(event),
        Err(e) => {
            log(format!("no hover event for the meters ({e}): the TAP's status says when a meter's hovered instead"));
            None
        }
    };
    let _ = unsafe { SetConsoleCtrlHandler(Some(on_ctrl), true) };
    // Shell item APIs (toast icons) need COM on this thread.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };

    // This run's SOCKS logins, before anything goes out.
    crate::net::begin();
    crate::net::follow(&config);
    crate::efficiency::own(&config);
    // What it says on the taskbar (cards, remotes, the PIMPBOX it starts) is in the language the settings choose.
    crate::speak(&config.language);
    log(format!("speaking {}", crate::lang::language().code));
    let mut d = Daemon {
        tvs: Default::default(),
        pimpers: Default::default(),
        twatch: Default::default(),
        load: Default::default(),
        modified: modified(&path),
        looked: None,
        strip: Vec::new(),
        path,
        config,
        sampler,
        applied: None,
        retry_apply: Instant::now(),
        mic: None,
        mic_unopened_said: false,
        mic_stale: true,
        consent_hot: Vec::new(),
        mic_unwatched: false,
        hot: Vec::new(),
        hot_since: None,
        mic_closed: Vec::new(),
        settle_early: false,
        app_names: HashMap::new(),
        mic_state: None,
        mic_level: None,
        next_level: Instant::now(),
        sent_level: -1.0,
        sent_tide: -1.0,
        sent_muted: None,
        alert_shown: false,
        failures: 0,
        last_inject: None,
        toasts: None,
        light: false,
        last_note: String::new(),
        watchdog: Watchdog::default(),
        outage: crate::outage::Watch::default(),
        outage_looked: None,
        trouble: crate::trouble::Watch::default(),
        crab: crate::crab::Watch::default(),
        deals: crate::money::deals::Watch::default(),
        microwave: crate::microwave::Watch::default(),
        bug: crate::shop::bug::Watch::default(),
        reader: crate::shop::reader::Watch::default(),
        tier: None,
        stuck: false,
        cooker: crate::cooker::Watch::default(),
        peace: None,
        claims: None,
        playing: crate::playing::Playing::default(),
        paused: false,
        tray: None,
        drilled: false,
        fps: 0,
        updates: Updates {
            result: Arc::default(),
            busy: false,
            manual: false,
            own: false,
            next: update::next_check(),
            found: None,
            told: None,
            since: Instant::now(),
            asked: false,
            tidied: false,
            failed: 0,
            warned: false,
        },
        unhooked_since: None,
        toasts_parked: false,
        tap_build: std::env::current_exe().ok().and_then(|e| pms_tap::build_of(&e.with_file_name("pms_tap.dll"))),
        swaps: 0,
        stale_tap: false,
        surveyed: None,
        taskbar_software: Vec::new(),
        no_taskbar_since: None,
        told_replaced: false,
        switching: crate::switching::Switching::this_run(),
        meter_failures: 0,
        welcoming: Arc::default(),
        novideo_looked: false,
        next_shell_check: Instant::now() + SHELL_CHECK,
        notices: Notices::default(),
        samples: Vec::new(),
        live_news: Vec::new(),
        stand_in,
        explorer_checked: None,
        leaks: crate::leaks::Watch::new(),
        impostor_since: None,
        between_since: None,
        told_trouble: false,
        drill: crate::crash::Drill::from_env(),
        tops: Default::default(),
        looking_changed: false,
        looking_seq: None,
    };
    if let Some(i) = incident {
        let time = crate::lastrun::local_time(i.at);
        d.notices.raise(notices::stopped_unexpectedly(&time, i.cause.as_deref()));
        // Benched for a crash of Explorer's when it stopped: still so, until Try again.
        if let Some((english, said)) = i.bench {
            log("the last run had stopped hooking Explorer after a crash, and so does this one");
            d.watchdog.bench(crate::watchdog::Why { english, said }, Kind::Crash);
            if let Some((_, english, said)) = d.watchdog.bench_kind() {
                crate::lastrun::benched(Some((english, said)));
            }
            d.quiet();
        }
    }
    if let Some((version, settings)) = crate::supervisor::went_back() {
        d.notices.raise(notices::upgrayedd(notices::Upgrayedd::WentBack { version: &version, settings }));
    }
    if !d.switching.on_trial() {
        d.switching.sweep();
    }
    update::say_version();
    if let Some(e) = &broken {
        let notice = notices::config(&d.path, e, !stand_in);
        d.notices.raise(notice);
    }
    // The feed (which turns native banners off) starts once the taskbar has our config (`apply`): toasts that came
    // before then would have nowhere to show. A previous run's leftovers go back meanwhile.
    Banners::load().restore();
    d.toasts_parked = true;
    d.tray = Tray::start(&d.path).map_err(|e| log(format!("no tray icon: {e}"))).ok();
    d.sync_tray();
    d.welcome();
    d.check_watchlist();
    let built = crate::version::built().map_or_else(|| "at an unknown time".to_string(), |at| format!("{} UTC", crate::version::utc_text(at)));
    log(format!("PimpMyShell {} (built {built}) on {}", crate::version::CURRENT, system::windows_version()));
    log(format!(
        "daemon up (pid {}): {}; backdrop {}; hot-mic {}; toasts {}; meters: {}",
        std::process::id(),
        d.path.display(),
        if d.config.backdrop.is_some() { "custom" } else { "stock" },
        if d.config.hotmic().is_some() { "on" } else { "off" },
        if d.config.toasts().is_some() { "on the taskbar (once it's ours)" } else { "Windows'" },
        d.sampler.describe(),
    ));

    watch_display();
    crate::pressure::start();
    // The room Jetsung's jacket reflects, as it was traced, and the settings listened to for NOVIDEO's window.
    crate::novideo::start();
    // `pms twaterama`, listened for.
    crate::twatch::listen_for_twaterama();
    // Containers left behind by copies of PimpMyShell that are gone, taken away once start-up's settled.
    crate::sandbox::sweep_later();
    let mut dark = false;
    let mut next_status = Instant::now();
    let began = Instant::now();
    crate::stuck::watch(stop);
    // Since when a window's been covering the taskbar, and whether that's been long enough to count.
    let (mut covered_since, mut was_hidden): (Option<Instant>, bool) = (None, false);
    loop {
        use crate::stuck::at;
        at("the tray's menu");
        if d.handle_tray() {
            log("exit from the tray");
            break;
        }
        let tick = Instant::now() >= next_status;
        crate::stuck::drill(began);
        at("the settings");
        d.reload_if_changed();
        at("the Media Pimper's windows");
        d.mind_the_pimpers(tick);
        at("the microphone");
        d.update_mic(tick);
        d.mind_the_microwave();
        d.cooker.follow(&d.config);
        d.keep_the_peace();
        at("Explorer's health");
        if tick && let Some(why) = d.watchdog.poll() {
            d.bench(why);
        }
        if tick && d.watchdog.retry_due(taskbar_pid(), Instant::now()) {
            d.resume();
        }
        if tick {
            crate::lastrun::alive();
            d.drill.check();
        }
        let active = d.active();
        // Meters and toast polls wake us often; checking on the TAP once a second is plenty.
        if active && (tick || d.applied.is_none()) {
            at("the taskbar");
            d.ensure();
            d.follow_theme();
            d.follow_power();
        }
        if active && tick {
            d.park_toasts_if_unhooked();
        }
        if tick {
            next_status = Instant::now() + STATUS_EVERY;
            at("updates and notices");
            d.pump_updates();
            d.pump_notices();
            at("the shell");
            d.survey_shell();
            d.check_taskbar_hidden(Instant::now());
            if dark != DISPLAY_OFF.load(Ordering::Relaxed) {
                dark = !dark;
                log(if dark { "the display's off: muted TwaTVs stop until it's back" } else { "the display's back" });
            }
            // Nobody can see the taskbar while a window fills its screen: after a moment of that, what's only drawn to be seen stops,
            // and it's back the moment the taskbar is.
            let covered = d.config.rest_when_covered && active && crate::games::taskbar_covered();
            covered_since = if covered { covered_since.or(Some(Instant::now())) } else { None };
            let hidden = covered_since.is_some_and(|t| t.elapsed() >= COVERED_AFTER);
            if hidden != was_hidden {
                was_hidden = hidden;
                log(if hidden { "the taskbar's covered: TVs and muted TwaTVs rest" } else { "the taskbar's in sight again" });
            }
            // PMS_BATTERY: as if on battery, for trying it on a PC that has none.
            let battery = on_battery() || std::env::var_os("PMS_BATTERY").is_some();
            crate::pressure::follow(d.config.rest_for_games);
            let pressure = crate::pressure::Pressure { hidden, ..crate::pressure::now() };
            at("the network and the disk");
            d.watch_for_trouble(!pressure.game && !hidden);
            d.mind_the_crab(!pressure.game && !hidden);
            d.mind_the_bug(!pressure.game && !hidden && !battery);
            d.mind_the_reader(!pressure.game && !hidden);
            d.mind_the_pixel();
            // What the PC's programs are up to, for P&D's takeovers: a look a minute, while a TV may show it.
            d.deals.look(active && !dark && !hidden && !pressure.game && crate::tv::sets(&d.config) > 0 && crate::money::here());
            // The TVs, and what they show: THC's weather and Earth's clouds (fetched only while there's a TV on the taskbar that
            // could show them, none while paused), the Media Pimper's signal as the settings have it.
            at("the TVs");
            d.playing.look(active && crate::tv::sets(&d.config) > 0, d.config.ph1_listens, d.tvs.on_ph1());
            d.tvs.update(&d.config, &d.path, active, battery, pressure, d.notices.is_waiting(notices::ACHIEVEMENTS), &d.playing);
            // Twatch's sets, here. (How far they make way for a game is in what they're told already.)
            at("the TwaTVs");
            let busy = d.load.busy(Instant::now());
            d.twatch.update(&d.config, active, battery, busy, dark, pressure);
            d.do_what_the_tvs_asked();
            d.do_what_the_sets_asked();
            at("memory");
            d.look_after_explorer();
            if d.watch_memory() || ENDS_WITH.load(Ordering::Relaxed) != 0 {
                break;
            }
            if let Some(version) = crate::twatch::newer_streamlink() {
                d.notices.raise(notices::newer_streamlink(&version, &crate::streamlink::version().unwrap_or_default()));
            }
            if crate::twatch::no_streamlink() {
                d.notices.raise(notices::no_streamlink());
            }
            for file in crate::parts::newly_missing() {
                d.notices.raise(notices::missing_part(file));
            }
        }
        if active {
            at("notifications");
            d.pump_toasts();
            at("the microphone's level");
            d.pump_mic_level();
            at("the meters");
            d.follow_looking();
            d.mind_the_claims();
            d.push_meters();
        }
        d.no_samples();
        let mut deadline = next_status;
        if let Some(due) = d.sampler.next_due().filter(|_| active) {
            deadline = deadline.min(due);
        }
        // Nothing's done about these until the taskbar's as the settings say.
        let applied = d.applied.is_some();
        if let Some(due) = d.tops.schedule.deadline().filter(|_| active && applied) {
            deadline = deadline.min(due);
        }
        if let Some(at) = d.mic_settles_at().filter(|_| applied) {
            deadline = deadline.min(at);
        }
        if d.mic_state.is_some() && applied {
            deadline = deadline.min(d.next_level);
        }
        if let Some(f) = d.toasts.as_ref().filter(|f| active && applied && f.given_back_until.is_none()) {
            // With nothing to read them from (Windows won't let us, or they've been given back to it), there's no reading to be woken for.
            if f.is_listening() {
                deadline = deadline.min(f.next_poll);
            }
            deadline = f.showing_until.map_or(deadline, |t| deadline.min(t));
            if f.wants_events(Instant::now()) {
                deadline = deadline.min(f.next_events);
            }
        }
        let wait = wait_ms(deadline.saturating_duration_since(Instant::now()));
        let mut events = vec![stop];
        events.extend(d.mic.as_ref().map(MicWatch::event));
        events.extend(d.tray.as_ref().map(Tray::event));
        let first_sample = events.len();
        events.extend(samples.iter().map(|(_, event)| *event));
        let looked_at = events.len();
        events.extend(looking);
        events.extend(d.toasts.as_ref().and_then(|f| f.listener.as_ref()).map(Listening::event));
        at("nothing");
        let woke = unsafe { WaitForMultipleObjects(&events, false, wait) };
        if woke == WAIT_OBJECT_0 {
            // The watcher's told as well: the event's closed before all of the ending is done.
            crate::stuck::exit_asked();
            break;
        }
        if looking.is_some() && woke.0.wrapping_sub(WAIT_OBJECT_0.0) as usize == looked_at {
            d.looking_changed = true;
        }
        // A sample card's asked for: the loop's next turn shows it, with the settings as they are by then (the settings' window
        // saves them before it asks).
        if let Some((kind, _)) = (woke.0.wrapping_sub(WAIT_OBJECT_0.0) as usize).checked_sub(first_sample).and_then(|i| samples.get(i)) {
            d.samples.push(*kind);
            d.looked = None;
        }
        if d.mic.is_some() && woke.0 == WAIT_OBJECT_0.0 + 1 {
            d.mic_stale = true;
        }
    }

    use crate::stuck::at;
    at("stopping what listens to the music");
    d.playing.stop();
    at("stopping the microwave");
    d.microwave.stop();
    d.cooker.stop();
    at("stopping the TVs");
    d.tvs.stop();
    at("stopping the TwaTVs");
    d.twatch.stop();
    at("putting the taskbar back");
    // What a remote asked for since the last look goes into the settings all the same: nothing looks again after this.
    d.do_what_the_tvs_asked();
    d.do_what_the_sets_asked();
    log(match send("reset") {
        Ok(r) => format!("stopping; {r}"),
        Err(e) => format!("stopping; TAP unreachable ({e})"),
    });
    if let Some(mut f) = d.toasts.take() {
        f.banners.restore();
    }
    crate::net::end();
    unsafe {
        for (_, event) in samples {
            CloseHandle(event).ok();
        }
        if let Some(event) = looking {
            CloseHandle(event).ok();
        }
        CloseHandle(stop).ok();
        CloseHandle(instance).ok();
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Autostart: HKCU Run key -> pmsd.exe (the windowless build of the daemon).

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_VALUE: PCWSTR = w!("PimpMyShell");

/// PimpMyShell was called SeaShell: carry over what that name kept, once - its config (to the new place, if there's
/// none there yet), the record of the notification banners it switched off (so they can be switched back on), the
/// start-at-sign-in entry (pointed at this copy), and the name its notifications went out under (dropped). The old
/// folder stays, for the user to remove.
pub fn migrate() {
    let Some(base) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return };
    let old = base.join("SeaShell");
    // Only where PimpMyShell has never had a config of its own, in either place it has kept one. Once it has, SeaShell's
    // never comes back: the old folder stays, and without the mark, removing your settings for a fresh start would bring
    // back SeaShell's instead of the defaults. Not `default_path()`: that would move a config.
    let config = config::config_dir().join("pms.toml");
    let carried = pms_tap::data_dir().join("seashell-carried-over.txt");
    let has_one = || config.exists() || config::legacy_path().exists();
    if old.join("seashell.toml").is_file() && !carried.exists() && has_one() {
        let _ = std::fs::create_dir_all(pms_tap::data_dir());
        let _ = std::fs::write(&carried, "");
    }
    if old.join("seashell.toml").is_file() && !carried.exists() && !has_one() {
        let banners = pms_tap::data_dir().join("banners.txt");
        for (from, to) in [(old.join("seashell.toml"), &config), (old.join("banners.txt"), &banners)] {
            if let Some(dir) = to.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if from.is_file() && std::fs::copy(&from, to).is_ok() {
                log(format!("carried over {} from SeaShell", to.display()));
            }
        }
        let _ = std::fs::write(&carried, "");
    }
    let had_autostart = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, w!("SeaShell"), RRF_RT_REG_SZ, None, None, None) } == ERROR_SUCCESS;
    if had_autostart {
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, w!("SeaShell")) };
        match autostart(&["on".to_string(), config::default_path().display().to_string()]) {
            Ok(m) => log(format!("start at sign-in moved over from SeaShell: {m}")),
            Err(e) => log(format!("couldn't move start at sign-in over from SeaShell: {e}")),
        }
    }
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, w!(r"Software\Classes\AppUserModelId\SeaShell")) };
    // Start at sign-in as the settings wrote it before 0.1.3: with the config's path, its old place. The daemon takes
    // that as the default anyway (config::given), but the path goes, so the entry names the exe alone, as the
    // installer's does. Its exe stays as it is (another copy's entry isn't pointed at this one); only that exact form
    // is touched.
    if let Some(cmd) = read_run()
        && let Some(plain) = without_legacy_config(&cmd, &config::legacy_path())
    {
        match write_run(&HSTRING::from(&plain)) {
            Ok(()) => log(format!("start at sign-in: {plain} (it pointed at the config's old location, {})", config::legacy_path().display())),
            Err(e) => log(format!("start at sign-in: {e}")),
        }
    }
}

pub fn autostart(args: &[String]) -> Result<String, String> {
    match args.first().map(String::as_str) {
        Some("on") => {
            let config = config::given(args.get(1).map(Into::into));
            let config = std::path::absolute(&config).map_err(|e| e.to_string())?;
            config::load(&config)?;
            let exe = crate::versions::pmsd().map_err(|e| e.to_string())?;
            if !exe.is_file() {
                return Err(format!("{} not found; `cargo build --release` builds it", exe.display()));
            }
            // The default config goes unnamed (pmsd finds it), as in the installer's entry: one that names it would
            // outlive a move of it.
            let cmd = if config::is_default(&config) {
                HSTRING::from(format!("\"{}\"", exe.display()))
            } else {
                HSTRING::from(format!("\"{}\" \"{}\"", exe.display(), config.display()))
            };
            write_run(&cmd)?;
            Ok(format!("at logon: {cmd}"))
        }
        Some("off") => {
            let err = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE) };
            if err != ERROR_SUCCESS {
                return Err(format!("removing Run value: {}", err.to_hresult().message()));
            }
            Ok("autostart off".into())
        }
        Some("status") | None => Ok(match read_run() {
            Some(cmd) => format!("at logon: {cmd}"),
            None => "autostart off".into(),
        }),
        Some(other) => Err(format!("unknown autostart subcommand `{other}` (on [config]|off|status)")),
    }
}

/// The start-at-sign-in entry's command line (HKCU Run, value PimpMyShell), if there's one.
fn read_run() -> Option<String> {
    let mut buf = [0u16; 2048];
    let mut size = (buf.len() * 2) as u32;
    let err = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size)) };
    (err == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
}

/// Writes the start-at-sign-in entry's command line.
fn write_run(cmd: &HSTRING) -> Result<(), String> {
    let bytes = unsafe { std::slice::from_raw_parts(cmd.as_ptr() as *const u8, (cmd.len() + 1) * 2) };
    let err = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, REG_SZ.0, Some(bytes.as_ptr() as _), bytes.len() as u32) };
    if err != ERROR_SUCCESS {
        return Err(format!("writing Run key: {}", err.to_hresult().message()));
    }
    Ok(())
}

/// A start-at-sign-in command line as the settings wrote it before 0.1.3, `"<exe>" "<config>"` with `<config>` the old
/// default (`legacy`): the same without it, `"<exe>"`. Anything else: None (left as it is).
fn without_legacy_config(cmd: &str, legacy: &Path) -> Option<String> {
    let (exe, rest) = cmd.strip_prefix('"')?.split_once('"')?;
    let config = rest.trim().strip_prefix('"')?.strip_suffix('"')?;
    Path::new(config).as_os_str().eq_ignore_ascii_case(legacy.as_os_str()).then(|| format!("\"{exe}\""))
}

/// Windows' light mode for the shell (taskbar, Start): what the taskbar's own look follows.
fn shell_light() -> bool {
    let mut v = 0u32;
    let mut size = 4u32;
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as _),
            Some(&mut size),
        )
    };
    err == ERROR_SUCCESS && v == 1
}

/// The cap while on battery power, unless `battery_fps` says otherwise.
const BATTERY_FPS: u32 = 30;

/// Windows has turned the display off (`watch_display`). Dimmed counts as on: it can still be seen. P&D holds its picture then
/// (money::here).
pub(crate) static DISPLAY_OFF: AtomicBool = AtomicBool::new(false);

/// GUID_CONSOLE_DISPLAY_STATE, which says 0 for off, 1 for on and 2 for dimmed.
const DISPLAY_STATE: windows_core::GUID = windows_core::GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);

unsafe extern "system" fn display_changed(_context: *const core::ffi::c_void, kind: u32, setting: *const core::ffi::c_void) -> u32 {
    use windows::Win32::System::Power::POWERBROADCAST_SETTING;
    use windows::Win32::UI::WindowsAndMessaging::PBT_POWERSETTINGCHANGE;
    if kind == PBT_POWERSETTINGCHANGE && !setting.is_null() {
        // SAFETY: that's what comes with PBT_POWERSETTINGCHANGE, and it's only read for as long as this call.
        let setting = unsafe { &*setting.cast::<POWERBROADCAST_SETTING>() };
        if setting.PowerSetting == DISPLAY_STATE && setting.DataLength >= 1 {
            DISPLAY_OFF.store(setting.Data[0] == 0, Ordering::Relaxed);
        }
    }
    0
}

/// Has Windows keep `DISPLAY_OFF` up to date, for as long as this process lasts. It says where things stand as soon as it's asked.
fn watch_display() {
    use windows::Win32::System::Power::{DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, PowerSettingRegisterNotification};
    use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK;
    let asked: &'static DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(display_changed), Context: std::ptr::null_mut() }));
    let mut registered = std::ptr::null_mut();
    let done = unsafe { PowerSettingRegisterNotification(&DISPLAY_STATE, DEVICE_NOTIFY_CALLBACK, HANDLE(std::ptr::from_ref(asked).cast_mut().cast()), &mut registered) };
    if done != ERROR_SUCCESS {
        log(format!("can't tell when the display turns off: error {}", done.0));
    }
}

/// Whether the PC runs on its battery (unplugged, discharging): not a desktop, nor a laptop on its charger.
fn on_battery() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    // ACLineStatus 0 = offline; BatteryFlag 128 = no battery, 255 = unknown.
    unsafe { GetSystemPowerStatus(&mut status) }.is_ok() && status.ACLineStatus == 0 && status.BatteryFlag != 128 && status.BatteryFlag != 255
}
/// What `apply` tells the TAP of `config`, the strip (`Sampler::define`'s) aside: from a taskbar reset, the look (`light`, the theme
/// Windows has or the settings say), the animations' frame rate (`fps`), where toasts go, the backdrop and the glows.
fn taskbar_commands(config: &Config, light: bool, fps: u32) -> Vec<String> {
    let mut cmds = vec!["reset".to_string(), format!("theme {}", if light { "light" } else { "dark" }), format!("pace {fps}")];
    cmds.push(format!("toast position {}", toast_position(config)));
    cmds.extend(config.backdrop.iter().flat_map(|b| b.commands(light)));
    cmds.extend(config.start_glow.iter().map(|g| g.command()));
    cmds.extend(config.app_glow.iter().map(|g| g.command()));
    cmds
}

fn toast_position(config: &Config) -> &str {
    config.toasts().map_or("tray", |t| t.position.as_str())
}

/// What a reload tells the TAP (`reload_plan`).
#[derive(Debug, Default, PartialEq)]
struct Plan {
    /// Sent as one batch.
    cmds: Vec<String>,
    /// What's shown of the microphone was taken down (the Hot Mic settings changed): it's said again, as new (`sync_mic`).
    mic_again: bool,
    /// The microphone's label was moved along the strip, which stays: where to.
    mic_at: Option<String>,
    /// Who's using it above the meters' tooltips was switched on or off, on a strip that stays.
    toptips: Option<bool>,
}

/// What a reload from settings `old` to `new` tells the TAP: what `apply` would tell it of `new` (`taskbar_commands`, and the
/// strip) where that's different from `old`, and only that, so that a save doesn't flash the whole taskbar back to stock. Not here:
/// the theme and the frame rate (`follow_theme` and `follow_power` see to those on the next tick, from the settings now), the
/// toasts' feed (started again on any change to `[toasts]`), and a strip whose meters changed (`Sampler::define`, which the caller
/// has). `strip`: there's a strip on the taskbar, and its meters are the same. `mic_shown`: something of the microphone shows.
fn reload_plan(old: &Config, new: &Config, light: bool, strip: bool, mic_shown: bool) -> Plan {
    let mut plan = Plan::default();
    if toast_position(old) != toast_position(new) {
        plan.cmds.push(format!("toast position {}", toast_position(new)));
    }
    if old.backdrop != new.backdrop {
        plan.cmds.push("backdrop off".to_string());
        plan.cmds.extend(new.backdrop.iter().flat_map(|b| b.commands(light)));
    }
    if old.start_glow != new.start_glow || old.app_glow != new.app_glow {
        plan.cmds.push("buttonglow off".to_string());
        plan.cmds.extend(new.start_glow.iter().map(|g| g.command()));
        plan.cmds.extend(new.app_glow.iter().map(|g| g.command()));
    }
    if old.hotmic != new.hotmic && mic_shown {
        plan.cmds.extend(["alert off".to_string(), "meters mic off".to_string()]);
        plan.mic_again = true;
    }
    // Where the microphone's label goes is the strip's (`define` says it first), but needs no new strip.
    if strip && old.mic_position() != new.mic_position() {
        plan.cmds.push(format!("meters micat {}", new.mic_position()));
        plan.mic_at = Some(new.mic_position().to_string());
    }
    // So is whether the meters' tooltips have who's using it above them.
    if strip && old.meter_top_users != new.meter_top_users {
        plan.cmds.push(crate::meters::toptips(new.meter_top_users));
        plan.toptips = Some(new.meter_top_users);
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_daemon_whose_run_it_is_may_be_ended() {
        let at = |unix: u64| (unix + 11_644_473_600) * 10_000_000;
        let began = 1_800_000_000;
        assert!(is_the_worker("pmsd.exe", at(began - 3), began) && is_the_worker("pms.exe", at(began), began));
        // Another program with its number, or one of ours that's come since.
        assert!(!is_the_worker("explorer.exe", at(began - 3), began) && !is_the_worker("pms-gui.exe", at(began - 3), began));
        assert!(!is_the_worker("pmsd.exe", at(began + 60), began));
    }

    fn settings(text: &str) -> Config {
        let config = config::parse(&format!("config_version = 2\n{text}")).unwrap();
        assert!(config.issues.is_empty(), "{:?}", config.issues);
        config
    }

    /// Every change to a setting that `apply` tells the TAP comes to it on a reload as well: what apply would send for the new settings
    /// and not for the old is in the reload's plan. (Two that didn't, toast and microphone positions, needed a full apply to show.)
    #[test]
    fn a_reload_tells_the_taskbar_what_apply_would() {
        let before = settings("");
        let changes = [
            "[toasts]\nposition = \"tv\"",
            "[toasts]\nenabled = false",
            "[hotmic]\nposition = \"start\"",
            "[hotmic]\ncolor = \"#00FF00\"",
            "[backdrop]\ngrain = 0.5",
            "[start_glow]\ncolor = \"#00FF00\"",
            "meter_top_users = false",
        ];
        for change in changes {
            let after = settings(change);
            assert!(before != after, "{change}: changes nothing");
            for (light, strip, mic_shown) in [(false, true, true), (true, true, false), (false, false, false)] {
                let plan = reload_plan(&before, &after, light, strip, mic_shown);
                let (was, now) = (taskbar_commands(&before, light, 0), taskbar_commands(&after, light, 0));
                for cmd in now.iter().filter(|c| !was.contains(c)) {
                    assert!(plan.cmds.contains(cmd), "{change}: a reload doesn't send `{cmd}`: {plan:?}");
                }
                // And `define`'s line for the microphone, while there's a strip to say it to.
                if strip && before.mic_position() != after.mic_position() {
                    let micat = format!("meters micat {}", after.mic_position());
                    assert!(plan.cmds.contains(&micat) && plan.mic_at.as_deref() == Some(after.mic_position()), "{change}: {plan:?}");
                }
                // And its line for who's using it.
                if strip && before.meter_top_users != after.meter_top_users {
                    assert!(plan.cmds.contains(&crate::meters::toptips(after.meter_top_users)) && plan.toptips == Some(after.meter_top_users), "{change}: {plan:?}");
                }
                assert_eq!(plan.mic_again, mic_shown && before.hotmic != after.hotmic, "{change}");
            }
            // And back again.
            let plan = reload_plan(&after, &before, false, true, false);
            let (was, now) = (taskbar_commands(&after, false, 0), taskbar_commands(&before, false, 0));
            for cmd in now.iter().filter(|c| !was.contains(c)) {
                assert!(plan.cmds.contains(cmd), "back from {change}: a reload doesn't send `{cmd}`: {plan:?}");
            }
        }
    }

    /// A save that changes nothing the taskbar shows (a TV's favorites, say) tells it nothing, and no strip, no `micat`.
    #[test]
    fn a_reload_that_changes_nothing_on_the_taskbar_sends_nothing() {
        let before = settings("");
        assert_eq!(reload_plan(&before, &before, false, true, true), Plan::default());
        assert_eq!(reload_plan(&before, &settings("shuffle_seconds = 77"), false, true, true), Plan::default());
        let moved = settings("[hotmic]\nposition = \"start\"");
        assert!(!reload_plan(&before, &moved, false, false, false).cmds.iter().any(|c| c.starts_with("meters micat")), "no strip, no label to move");
    }

    #[test]
    fn the_wait_rounds_up() {
        assert_eq!(wait_ms(Duration::ZERO), 0);
        // Under a millisecond left is a millisecond's wait, not none, which would spin.
        assert_eq!(wait_ms(Duration::from_micros(300)), 1);
        assert_eq!(wait_ms(Duration::from_micros(1000)), 1);
        assert_eq!(wait_ms(Duration::from_micros(1001)), 2);
        assert_eq!(wait_ms(Duration::from_secs(u64::MAX)), u32::MAX - 1);
    }

    #[test]
    fn sign_in_entry_loses_the_old_config_path() {
        let legacy = Path::new(r"C:\Users\U\AppData\Local\PimpMyShell\pms.toml");
        let exe = r#""C:\Users\U\AppData\Local\Programs\PimpMyShell\pmsd.exe""#;
        // As the settings wrote it before 0.1.3 (any case): the exe alone.
        assert_eq!(without_legacy_config(&format!(r#"{exe} "C:\Users\U\AppData\Local\PimpMyShell\pms.toml""#), legacy).as_deref(), Some(exe));
        assert_eq!(without_legacy_config(&format!(r#"{exe} "c:\users\u\appdata\local\pimpmyshell\PMS.TOML""#), legacy).as_deref(), Some(exe));
        // Already plain (the installer's), or another config: left alone.
        assert_eq!(without_legacy_config(exe, legacy), None);
        assert_eq!(without_legacy_config(&format!(r#"{exe} "D:\mine.toml""#), legacy), None);
        assert_eq!(without_legacy_config("pmsd.exe", legacy), None);
    }

    #[test]
    fn failing_update_checks_are_warned_of_when_they_wont_mend() {
        let (now, day) = (100 * 24 * 3600, 24 * 3600);
        assert!(warn_of_failure(true, 1, Some(now - 60), now), "a sandbox that can't be made: at once");
        assert!(!warn_of_failure(false, 1, None, now) && !warn_of_failure(false, 2, None, now), "a check or two that failed is the network's day");
        assert!(warn_of_failure(false, 3, None, now), "three, and none has ever worked");
        assert!(!warn_of_failure(false, 9, Some(now - 2 * day), now), "a check worked two days ago");
        assert!(warn_of_failure(false, 3, Some(now - 8 * day), now), "none for more than a week");
    }

    /// A sample card looks as its kind does under any settings, comes at once, and stays for the toasts' own time; the rest look
    /// as the settings say.
    #[test]
    fn a_sample_card_looks_as_its_kind_whatever_the_settings() {
        use crate::config::Toasts;
        let all_gold = Toasts { style: "pimped".into(), ptv_style: "pimped".into(), ..Toasts::default() };
        let all_plain = Toasts { ptv_style: "same".into(), ..Toasts::default() };
        for cfg in [Toasts::default(), all_gold.clone(), all_plain.clone()] {
            for kind in Sample::ALL {
                let card = Incoming::sample(kind, None);
                assert_eq!(card_style(&cfg, &card), kind.style());
                assert!(may_come(&card, &std::collections::HashMap::from([(String::new(), Instant::now())]), Some(Instant::now()), Instant::now()));
                assert_eq!(front_ms(&cfg, &card, 1), cfg.ptv_ms(kind).unwrap_or(cfg.duration_ms));
            }
        }
        // One that isn't a sample: PTV's news on its own card, or gold, or as the rest; and anything else as the rest.
        let mut news = Incoming::own(1, "", "", None);
        (news.ptv, news.scene) = (true, Some("ptv-fill"));
        assert_eq!((card_style(&Toasts::default(), &news), card_style(&all_gold, &news), card_style(&all_plain, &news)), ("ptv-fill", "pimped", ""));
        let mail = Incoming::test(2, "mail");
        assert_eq!((card_style(&Toasts::default(), &mail), card_style(&all_gold, &mail)), ("", "pimped"));
    }

    /// PTV's two cards stay as long as their settings say, the real news as its sample, however they're drawn: somebody's gone
    /// as briefly as any news with more behind it, a flush its whole time. The rest keep the toasts' own times.
    #[test]
    fn ptvs_cards_stay_for_their_own_times() {
        use crate::config::Toasts;
        let d = Toasts::default();
        assert_eq!((d.ptv_went_ms, d.ptv_flushed_ms), (7000, 50_000));
        let mine = Toasts { ptv_went_ms: 12_000, ptv_flushed_ms: 90_000, ptv_style: "pimped".into(), ..Toasts::default() };
        let went = notice_card(1, &notices::iss_went(43.0, 2.0), None);
        let flushed = notice_card(2, &notices::iss_flushed(4.0), None);
        for cfg in [d.clone(), mine.clone(), Toasts { ptv_style: "same".into(), ..mine.clone() }] {
            assert_eq!(front_ms(&cfg, &went, 1), cfg.ptv_went_ms);
            assert_eq!(front_ms(&cfg, &went, 3), cfg.ptv_went_ms.min(QUEUED_TOAST_MS));
            assert_eq!(front_ms(&cfg, &flushed, 1), cfg.ptv_flushed_ms);
            assert_eq!(front_ms(&cfg, &flushed, 3), cfg.ptv_flushed_ms, "a flush keeps its time with more behind it");
            assert_eq!(front_ms(&cfg, &Incoming::sample(Sample::Went, None), 1), front_ms(&cfg, &went, 1));
            assert_eq!(front_ms(&cfg, &Incoming::sample(Sample::Flushed, None), 1), front_ms(&cfg, &flushed, 1));
        }
        // Not PTV's: a card of ours that isn't news, news that isn't PTV's, and somebody else's that happens to name a scene.
        assert_eq!(front_ms(&mine, &notice_card(3, &notices::console_spared(), None), 1), LONG_TOAST_MS);
        assert_eq!(front_ms(&mine, &notice_card(4, &notices::favorite_live(&["crab".to_string()], None), None), 1), mine.duration_ms);
        let mut stranger = Incoming::test(5, "mail");
        stranger.scene = Some("ptv-drain");
        assert_eq!(front_ms(&mine, &stranger, 1), mine.duration_ms);
        // One that waits for an answer still stays until it's given.
        let mut asking = notice_card(6, &notices::iss_flushed(4.0), None);
        asking.sticky = true;
        assert_eq!(front_ms(&mine, &asking, 1), 0);
    }

    /// The card that says a favorite's live shows the favorite's own picture, round, with our logo small beside the name; with
    /// no picture, it's the card it always was.
    #[test]
    fn the_card_for_a_favorite_gone_live_carries_their_picture() {
        let (logo, face) = (PathBuf::from(r"C:\data\logo.png"), PathBuf::from(r"C:\data\faces\crab.png"));
        let live = |face: Option<PathBuf>| notice_card(7, &notices::favorite_live(&["crab".to_string(), "lobster".to_string()], face), Some(logo.clone()));
        let card = live(Some(face.clone()));
        assert_eq!((card.logo.as_ref(), card.circle, card.icon.as_ref()), (Some(&face), true, Some(&logo)));
        assert_eq!((card.id, card.title.as_str(), card.app.as_str(), card.long), (7, "crab and lobster are live", "PimpMyShell", false));
        let said = card.command(5000, "", 1, None, &[]);
        assert!(said.contains(r"logo=C:\data\faces\crab.png") && said.contains("circle=1") && said.contains(r"icon=C:\data\logo.png"), "{said}");
        // Without one: our logo, square, and no small one.
        let plain = live(None);
        assert_eq!((plain.logo.as_ref(), plain.circle, plain.icon.as_ref()), (Some(&logo), false, None));
        let said = plain.command(5000, "", 1, None, &[]);
        assert!(said.contains(r"logo=C:\data\logo.png") && said.contains("circle=0") && !said.contains("faces"), "{said}");
        // Any other notice is as it was, too.
        let other = notice_card(8, &notices::console_spared(), Some(logo.clone()));
        assert_eq!((other.logo.as_ref(), other.circle, other.icon.as_ref(), other.long), (Some(&logo), false, None, true));
    }

    #[test]
    fn a_flood_of_notifications_is_a_few_cards() {
        let mut queue = VecDeque::new();
        // A thousand from one app, while its card waits: one card, the newest, standing for the rest.
        assert!(queue_up(&mut queue, Incoming::test(1, "chat")));
        for id in 2..=1000 {
            assert!(!queue_up(&mut queue, Incoming::test(id, "chat")));
        }
        assert_eq!((queue.len(), queue[0].id, queue[0].more), (1, 1000, 999));
        // Another app's waits as its own; a call never joins anything; nor does one with progress to show.
        assert!(queue_up(&mut queue, Incoming::test(2000, "mail")));
        let mut call = Incoming::test(2001, "chat");
        call.sticky = true;
        assert!(queue_up(&mut queue, call));
        let mut counting = Incoming::test(2002, "chat");
        counting.progress = Some(0.5);
        assert!(queue_up(&mut queue, counting));
        assert!(!queue_up(&mut queue, Incoming::test(2003, "chat")), "but the next plain one joins the one waiting");
        assert_eq!(queue.len(), 4);
        assert_eq!(queue[0].more, 1000);

        let now = Instant::now();
        let mut last = std::collections::HashMap::new();
        assert!(may_come(&queue[0], &last, None, now));
        last.insert("chat".to_string(), now);
        assert!(!may_come(&queue[0], &last, None, now + Duration::from_secs(1)), "its app had a card a moment ago");
        assert!(may_come(&queue[0], &last, None, now + APP_GAP), "and then it may");
        assert!(!may_come(&queue[1], &last, Some(now), now + Duration::from_millis(100)), "another app's waits a moment after any card");
        assert!(may_come(&queue[2], &last, Some(now), now), "a call never waits");
        // The notification center's looked at less often as it fills up.
        assert_eq!(toast_poll(0), TOAST_POLL);
        assert!(toast_poll(1000) > Duration::from_secs(2) && toast_poll(100_000) == Duration::from_secs(3));
    }
}
