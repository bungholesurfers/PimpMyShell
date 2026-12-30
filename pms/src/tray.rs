//! The daemon's notification-area icon, in the manner of Nagare's: the logo (the crab and its dollar), and a menu.
//!
//!   PimpMyShell X.Y.Z | Paused | Stopped: (why)
//!   Settings              (also a left click)
//!   Pause                 the standard taskbar until resumed
//!   Try again             in Pause's place, only after the watchdog gave up (watchdog.rs)
//!   Start when I sign in
//!   Check for updates     or, with one found, Install PimpMyShell X… (which asks first), or its page
//!   Open log
//!   Exit                  stops the daemon, which puts the standard taskbar back
//!
//! It runs on a thread of its own with a hidden window (the shell talks to icons through one), and comes back when
//! explorer does: explorer broadcasts "TaskbarCreated" to every top-level window when it starts. Settings, the log
//! and sign-in are handled here; what the daemon must do (pause, retry, exit) is queued for it with an event set.
//!
//! The first time an exe shows its icon, it's put on the taskbar itself rather than in the overflow, as Settings >
//! Personalization > Taskbar > Other system tray icons would; an icon the user puts away later stays away.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{HSTRING, PCWSTR, w};

use crate::config::Config;
use crate::lang::tray as t;
use crate::log;

/// What the daemon is asked to do.
#[derive(Clone, PartialEq, Debug)]
pub enum Command {
    /// Pause (stock taskbar) or resume.
    TogglePause,
    /// The microwave: out on the taskbar, or away if it's out.
    Microwave,
    /// One more TV on the taskbar, or one more Twatch TV.
    AddTv,
    AddTwatchTv,
    /// One of the widgets that ship, taken off the taskbar before: back, by its label.
    PutBack(String),
    /// Hook explorer again after the watchdog gave up.
    Retry,
    /// Check for a newer version now.
    CheckUpdate,
    /// Install the version that's downloaded: the user said yes to that one.
    InstallUpdate(String),
    /// The answer to whether software update may check by itself.
    /// The answer to the update question: None if it was closed without one.
    UpdateConsent(Option<bool>),
    /// Turn the taskbar's toasts off, notifications staying Windows' (asked from a notice: notices.rs).
    KeepNativeToasts,
    /// Restart one of PimpMyShell's programs that's holding far too much memory (leaks.rs), as its notice was answered:
    /// which process, and whether it's to be done without asking from now on.
    EndLeak(u32, bool),
    /// *Shut up, computer*: stop asking before a notification opens something.
    StopConfirmingClicks,
    /// A notification did what it was clicked for: out of the notification center, as Windows does.
    RemoveToast(u32),
    /// Save what a developer would need to see, and show where it went.
    SaveReport,
    Exit,
}

/// What the menu shows of the daemon.
#[derive(Clone, Default, PartialEq)]
pub struct State {
    pub paused: bool,
    /// Why the watchdog stopped hooking explorer.
    pub benched: Option<String>,
    /// A newer version: downloaded and checked (`ready`, so the menu offers to install it), or only out (this copy
    /// can't install it, so the menu opens its page).
    pub update: Option<Offer>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Offer {
    pub version: String,
    pub ready: bool,
}

struct Shared {
    hwnd: Mutex<isize>,
    /// Set when something is queued for the daemon.
    wake: isize,
    queued: Mutex<Vec<Command>>,
    state: Mutex<State>,
    balloon: Mutex<Option<(String, String)>>,
    config: PathBuf,
}

static SHARED: OnceLock<Shared> = OnceLock::new();

const ICON_ID: u32 = 1;
const WM_TRAY: u32 = WM_APP + 1;
/// The daemon changed `state`: refresh the tooltip.
const WM_STATE: u32 = WM_APP + 2;
/// Show the queued balloon.
const WM_BALLOON: u32 = WM_APP + 3;
/// Twaterama's keys have changed: registered again (`twaterama_keys`).
const WM_KEYS: u32 = WM_APP + 4;
/// Twaterama's keys, as Windows knows them for this window.
const RAMA_KEYS: i32 = 1;
/// The version that's ready was asked for, on its card (`ask_to_install`).
const WM_INSTALL: u32 = WM_APP + 5;
/// What Twaterama's keys are to be (`[twatch] twaterama_key`).
static RAMA_KEYS_ARE: Mutex<String> = Mutex::new(String::new());
/// The keyboard's "select" on the icon (NIN_SELECT | NINF_KEY), which the bindings lack.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
const ID_SETTINGS: usize = 1;
const ID_PAUSE: usize = 2;
const ID_RETRY: usize = 3;
const ID_AUTOSTART: usize = 4;
const ID_LOG: usize = 5;
const ID_REPORT: usize = 50;
const ID_EXIT: usize = 6;
const ID_UPDATE: usize = 7;
const ID_CHECK: usize = 8;
const ID_MICROWAVE: usize = 9;
const ID_ADD_TV: usize = 10;
const ID_ADD_TWATCH: usize = 11;
/// From here up: the widgets that ship and have been taken off, to put back.
const ID_PUT_BACK: usize = 100;
/// Lists the exes whose first start has put the icon on the taskbar, one path a line.
const PINNED: &str = "tray-pinned.txt";

pub struct Tray;

impl Tray {
    /// Puts up the icon. `config` is what Settings and sign-in are given.
    pub fn start(config: &Path) -> Result<Tray, String> {
        let wake = unsafe { CreateEventW(None, false, false, PCWSTR::null()) }.map_err(|e| e.to_string())?;
        let shared = Shared {
            hwnd: Mutex::new(0),
            wake: wake.0 as isize,
            queued: Mutex::default(),
            state: Mutex::default(),
            balloon: Mutex::default(),
            config: config.to_path_buf(),
        };
        SHARED.set(shared).map_err(|_| "the tray is up already")?;
        std::thread::Builder::new().name("tray".into()).spawn(run).map_err(|e| e.to_string())?;
        std::thread::Builder::new().name("tray pin".into()).spawn(pin).map_err(|e| e.to_string())?;
        Ok(Tray)
    }

    /// Set when the menu queued something: wait on it with the daemon's other events.
    pub fn event(&self) -> HANDLE {
        HANDLE(shared().wake as *mut _)
    }

    pub fn take(&self) -> Vec<Command> {
        std::mem::take(&mut *shared().queued.lock().unwrap())
    }

    pub fn set_state(&self, state: State) {
        let mut s = shared().state.lock().unwrap();
        if *s != state {
            *s = state;
            drop(s);
            post(WM_STATE);
        }
    }

    /// A notification in PimpMyShell's name, with its logo; or, where Windows won't take that, a balloon from the icon
    /// (which Windows names after the exe, "pmsd.exe"). From a thread with COM, like the daemon's.
    pub fn notify(&self, title: &str, text: &str) {
        if let Err(e) = toast(title, text) {
            log(format!("tray: no toast ({e}); a balloon instead"));
            *shared().balloon.lock().unwrap() = Some((title.into(), text.into()));
            post(WM_BALLOON);
        }
    }

    /// Asks whether software update may check GitHub by itself (the first run's question: until it's answered,
    /// nothing is checked); the answer comes back as `Command::UpdateConsent`: OK says yes, *Don't check* says no, and
    /// closing the question says nothing, so that it's asked again at the next start. `latest`: the channel is the latest release's (the
    /// question shows both channels' addresses, and which this is); `itself`: new versions would install themselves, and it says so. On a thread of its own, so the daemon goes on while the question waits.
    pub fn ask_update_consent(&self, latest: bool, itself: bool) {
        let _ =
            std::thread::Builder::new().name("update question".into()).spawn(move || queue(Command::UpdateConsent(update_question(latest, itself))));
    }
}

/// The question whether software update may check by itself, waiting for the answer. Closing it (its x, Esc) is no answer:
/// nothing's kept, nothing's checked, and it's asked again at the next start, as its note says. Where there's no task dialog, a
/// Yes/No message box (which can't be closed without an answer).
pub fn update_question(latest: bool, itself: bool) -> Option<bool> {
    let (heading, intro, yes) = if itself { (t::ITSELF_HEADING, t::ITSELF_INTRO, t::ITSELF_YES) } else { (t::CONSENT_HEADING, t::CONSENT_INTRO, t::CONSENT_YES) };
    if let Some(pressed) = modern_ask(heading.t(), intro.t(), None, &[yes.t(), t::CONSENT_NO.t()], None, &[], &consent_details(latest), t::CONSENT_NOTE.t()) {
        return match pressed {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        };
    }
    let content = consent_text(latest, itself);
    match task_dialog(heading.t(), &content, &[(NO_CHECKS, t::CONSENT_NO.t())], true, IDOK.0, true) {
        Ok(pressed) if pressed == IDOK.0 => Some(true),
        Ok(pressed) if pressed == NO_CHECKS => Some(false),
        Ok(_) => None,
        Err(e) => {
            log(format!("tray: no task dialog ({e}); a message box instead"));
            Some(message_box(&format!("{content}\n\n{}", if itself { t::ITSELF_ASK } else { t::CONSENT_ASK }.t()), true))
        }
    }
}

/// A question as a WinUI 3 window, the settings' look (`pms-gui --ask`, beside this exe), where the PC has the
/// Windows App Runtime: the button pressed, 1 for the first, or 0 for the window closed without one. None where
/// there's no such window (no pms-gui.exe here, no runtime): ask another way.
fn modern(heading: &str, text: &str, link: Option<&str>, buttons: &[&str]) -> Option<u32> {
    modern_with(heading, text, link, buttons, None, &[])
}

/// `modern`, with a checkbox and the note it shows once it's checked (being checked adds `CHECKED` to the answer), and
/// rows of exact details, each a label and a value.
fn modern_with(heading: &str, text: &str, link: Option<&str>, buttons: &[&str], check: Option<(&str, &str)>, rows: &[(String, String)]) -> Option<u32> {
    modern_ask(heading, text, link, buttons, check, rows, &[], "")
}

/// Everything a question window can have: `details`, facts grouped on a card under the words, and `note`, a quieter last line.
#[allow(clippy::too_many_arguments)]
fn modern_ask(heading: &str, text: &str, link: Option<&str>, buttons: &[&str], check: Option<(&str, &str)>, rows: &[(String, String)], details: &[(String, String)], note: &str) -> Option<u32> {
    let exe = std::env::current_exe().ok()?.with_file_name("pms-gui.exe");
    if !exe.is_file() {
        return None;
    }
    // What it asks goes down its stdin: what a notification said, and the paths and arguments it would open, aren't for its
    // command line, where any program can read them.
    let mut args: Vec<String> = ["--heading", heading, "--text", text].map(String::from).to_vec();
    if let Some(link) = link {
        args.extend(["--link".into(), link.into()]);
    }
    for b in buttons {
        args.extend(["--button".into(), b.to_string()]);
    }
    if let Some((label, note)) = check {
        args.extend(["--check".into(), label.into(), "--check-note".into(), note.into()]);
    }
    for (label, value) in rows {
        args.extend(["--row".into(), label.clone(), value.clone()]);
    }
    for (label, value) in details {
        args.extend(["--detail".into(), label.clone(), value.clone()]);
    }
    if !note.is_empty() {
        args.extend(["--note".into(), note.into()]);
    }
    let mut ask = std::process::Command::new(exe);
    ask.arg("--ask").stdin(std::process::Stdio::piped());
    // Its window comes up in front: the daemon may give it the foreground (it can't take it itself).
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let mut child = match pms_spawn::apart(|| ask.spawn()) {
        Ok(child) => child,
        Err(e) => {
            log(format!("tray: pms-gui --ask: {e}"));
            return None;
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        if let Err(e) = stdin.write_all(crate::question_lines(&args).as_bytes()) {
            log(format!("tray: pms-gui --ask: {e}"));
        }
    }
    // Waiting, this thread goes on handling its windows' messages, as a message box's would: the tray's thread asks
    // too (Install), and its icon must stay alive meanwhile.
    use std::os::windows::io::AsRawHandle;
    let process = HANDLE(child.as_raw_handle());
    if let Some(job) = questions_job()
        && let Err(e) = unsafe { windows::Win32::System::JobObjects::AssignProcessToJobObject(job, process) }
    {
        log(format!("tray: pms-gui --ask: couldn't tie it to this process: {e}"));
    }
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                log(format!("tray: pms-gui --ask: {e}"));
                return None;
            }
        }
        unsafe {
            MsgWaitForMultipleObjects(Some(&[process]), false, u32::MAX, QS_ALLINPUT);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    };
    status.code().and_then(|c| u32::try_from(c).ok()).filter(|&c| c < 255)
}

/// The job the question windows are in, which ends them when this process does, however that happens: a question whose daemon has
/// gone has nobody to answer, and a daemon that starts again asks again.
/// Ties one of pms-gui's windows that the daemon opened (NOVIDEO's, say) to the daemon: it goes when the daemon does.
pub(crate) fn tie_question(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
    if let Some(job) = questions_job()
        && let Err(e) = unsafe { windows::Win32::System::JobObjects::AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())) }
    {
        log(format!("tray: pms-gui: couldn't tie it to this process: {e}"));
    }
}

fn questions_job() -> Option<HANDLE> {
    use windows::Win32::System::JobObjects::*;
    static JOB: std::sync::OnceLock<Option<isize>> = std::sync::OnceLock::new();
    let job = JOB.get_or_init(|| unsafe {
        let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size).ok()?;
        Some(job.0 as isize)
    });
    job.map(|h| HANDLE(h as *mut std::ffi::c_void))
}

/// What `pms-gui --ask` adds to its answer for a checked box.
const CHECKED: u32 = 16;

/// The answer to `ask_click`.
pub struct ClickAnswer {
    pub yes: bool,
    /// *Shut up, computer*: don't ask again.
    pub quiet: bool,
}

/// Asks whether a notification may do what clicking it does: `question`, what it's about, and each thing it would
/// touch, as `rows`. Waits for the answer; closing the question says no. Where it can't be a WinUI window, a task dialog
/// asks, without the checkbox.
pub fn ask_click(about: &str, question: &str, rows: &[(String, String)]) -> ClickAnswer {
    let from = about;
    match modern_with(question, from, None, &[t::CLICK_YES.t(), t::CLICK_NO.t()], Some((t::CLICK_QUIET.t(), t::CLICK_QUIET_NOTE.t())), rows) {
        Some(answer) => ClickAnswer { yes: answer % CHECKED == 1, quiet: answer >= CHECKED },
        None => {
            let details: Vec<String> = rows.iter().map(|(label, value)| format!("{label}:\n{value}")).collect();
            ClickAnswer { yes: explain(question, &format!("{from}\n\n{}", details.join("\n\n")), &[t::CLICK_YES.t()]).is_some(), quiet: false }
        }
    }
}

/// The update question in its window (`CONSENT_INTRO`, `CONSENT_NOTE`): what it does, the addresses it uses together, and when
/// nothing happens.
fn consent_details(latest: bool) -> Vec<(String, String)> {
    let (stable, releases, files) = (crate::update::STABLE_URL, crate::update::RELEASES_PAGE, crate::update::RELEASE_FILES);
    let channel = |id: crate::lang::tray::Id, yours: bool| if yours { t::CONSENT_YOURS.with(&[("channel", &id.t())]) } else { id.t().to_string() };
    vec![
        (channel(t::CONSENT_STABLE, !latest), stable.to_string()),
        (channel(t::CONSENT_LATEST, latest), releases.to_string()),
        (t::CONSENT_DOWNLOADS.t().to_string(), files.to_string()),
    ]
}

/// The same, in words only, for where there's no window to group them in.
fn consent_text(latest: bool, itself: bool) -> String {
    let (stable, releases, files) = (crate::update::STABLE_URL, crate::update::RELEASES_PAGE, crate::update::RELEASE_FILES);
    let on = if latest { t::CONSENT_ON_LATEST.t() } else { t::CONSENT_ON_STABLE.t() };
    if itself { t::ITSELF_TEXT } else { t::CONSENT_TEXT }.with(&[("on", &on), ("stable", &stable), ("latest", &releases), ("files", &files)])
}

/// The question's button that says no.
const NO_CHECKS: i32 = 100;

/// A notice's explanation (notices.rs), with what can be done as buttons (the first is the default), waiting until
/// it's put away: the button pressed, by its place in `choices`, or None for Close. Where there's no task dialog, a
/// message box, which offers the first.
pub fn explain(instruction: &str, content: &str, choices: &[&str]) -> Option<usize> {
    let mut buttons = choices.to_vec();
    buttons.push(t::CLOSE.t());
    if let Some(pressed) = modern(instruction, content, None, &buttons) {
        return (pressed as usize).checked_sub(1).filter(|&i| i < choices.len());
    }
    // A task dialog and a message box don't scroll: a long text, a license say, would run off the screen unread. It goes to
    // Notepad, where it can be read whole, and the question is asked beside it.
    let in_notepad;
    let content = match read_in_notepad(instruction, content) {
        Some(note) => {
            in_notepad = note;
            in_notepad.as_str()
        }
        None => content,
    };
    const FIRST: i32 = 101;
    let buttons: Vec<(i32, &str)> = choices.iter().enumerate().map(|(i, c)| (FIRST + i as i32, *c)).collect();
    let default = if choices.is_empty() { IDCLOSE.0 } else { FIRST };
    match task_dialog(instruction, content, &buttons, false, default, false) {
        Ok(pressed) => usize::try_from(pressed - FIRST).ok().filter(|&i| i < choices.len()),
        Err(e) => {
            log(format!("tray: no task dialog ({e}); a message box instead"));
            match choices.first() {
                Some(c) => message_box(&format!("{instruction}\n\n{content}\n\n{c}?"), true).then_some(0),
                None => {
                    message_box(&format!("{instruction}\n\n{content}"), false);
                    None
                }
            }
        }
    }
}

/// How long a text a task dialog can show whole.
const FITS_IN_A_DIALOG: usize = 900;

/// Opens `content` in Notepad, if it's too long for a dialog: what the dialog says instead. None if it fits, or Notepad wouldn't.
fn read_in_notepad(heading: &str, content: &str) -> Option<String> {
    if content.chars().count() <= FITS_IN_A_DIALOG {
        return None;
    }
    let file = std::env::temp_dir().join("PimpMyShell, to read.txt");
    std::fs::write(&file, format!("{heading}\r\n\r\n{}", content.replace('\n', "\r\n"))).ok()?;
    pms_spawn::apart(|| std::process::Command::new("notepad.exe").arg(&file).spawn()).ok()?;
    Some(t::IN_NOTEPAD.t().into())
}

/// A message box in front of everything: Yes/No (true for yes), or just OK.
fn message_box(text: &str, ask: bool) -> bool {
    let style = if ask { MB_YESNO | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("PimpMyShell"), style | MB_SETFOREGROUND | MB_TOPMOST) == IDYES }
}

/// A task dialog under PimpMyShell's name and logo: `instruction` over `content`, `buttons` (id, label) beside the
/// common OK (`ok`; otherwise Close), `default` the one Enter presses; `links`: the content's `<a href="...">`s are
/// links, opened in the browser when clicked. It waits, and gives the id pressed (closing it with its x or Esc
/// presses the common button). Err where there's no task dialog (comctl32 before version 6, which the daemon's
/// manifest asks for; it's looked up rather than imported, so that an exe without that manifest, a test's, still
/// starts).
fn task_dialog(instruction: &str, content: &str, buttons: &[(i32, &str)], ok: bool, default: i32, links: bool) -> Result<i32, String> {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows::Win32::UI::Controls::*;
    use windows_core::{BOOL, HRESULT};
    type TaskDialogIndirect = unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut BOOL) -> HRESULT;

    let comctl = unsafe { LoadLibraryW(w!("comctl32.dll")) }.map_err(|e| e.to_string())?;
    let found = unsafe { GetProcAddress(comctl, windows_core::s!("TaskDialogIndirect")) }.ok_or("comctl32 has no TaskDialogIndirect")?;
    let show: TaskDialogIndirect = unsafe { std::mem::transmute(found) };
    let module = unsafe { GetModuleHandleW(PCWSTR::null()) }.map_err(|e| e.to_string())?;
    // The logo, from the exe's own icon (resource number 1: the icon group pms-res writes); an exe without one (an
    // example's) goes without.
    let side = unsafe { GetSystemMetrics(SM_CXICON) }.max(32);
    let logo = unsafe { LoadImageW(Some(module.into()), PCWSTR(std::ptr::without_provenance(1)), IMAGE_ICON, side, side, LR_DEFAULTCOLOR) };
    let logo = logo.map_or(HICON::default(), |h| HICON(h.0));
    let (instruction, content) = (HSTRING::from(instruction), HSTRING::from(content));
    let labels: Vec<HSTRING> = buttons.iter().map(|(_, l)| HSTRING::from(*l)).collect();
    let buttons: Vec<TASKDIALOG_BUTTON> =
        buttons.iter().zip(&labels).map(|((id, _), l)| TASKDIALOG_BUTTON { nButtonID: *id, pszButtonText: PCWSTR(l.as_ptr()) }).collect();
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hInstance: module.into(),
        // Links only where asked for: a config error's line could look like one.
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION
            | if logo.is_invalid() { TASKDIALOG_FLAGS(0) } else { TDF_USE_HICON_MAIN }
            | if links { TDF_ENABLE_HYPERLINKS } else { TASKDIALOG_FLAGS(0) },
        dwCommonButtons: if ok { TDCBF_OK_BUTTON } else { TDCBF_CLOSE_BUTTON },
        pszWindowTitle: w!("PimpMyShell"),
        Anonymous1: TASKDIALOGCONFIG_0 { hMainIcon: logo },
        pszMainInstruction: PCWSTR(instruction.as_ptr()),
        pszContent: PCWSTR(content.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: if buttons.is_empty() { std::ptr::null() } else { buttons.as_ptr() },
        nDefaultButton: default,
        pfCallback: Some(on_top),
        ..Default::default()
    };
    let mut pressed = 0;
    let shown = unsafe { show(&config, &mut pressed, std::ptr::null_mut(), std::ptr::null_mut()) }.ok();
    if !logo.is_invalid() {
        let _ = unsafe { DestroyIcon(logo) };
    }
    shown.map_err(|e| e.to_string())?;
    Ok(pressed)
}

/// A task dialog comes up in front, as a message box with MB_TOPMOST and MB_SETFOREGROUND does; its links open in
/// the browser (only https ones: ours).
unsafe extern "system" fn on_top(
    hwnd: HWND,
    msg: windows::Win32::UI::Controls::TASKDIALOG_NOTIFICATIONS,
    _: WPARAM,
    lparam: LPARAM,
    _: isize,
) -> windows_core::HRESULT {
    use windows::Win32::UI::Controls::{TDN_CREATED, TDN_HYPERLINK_CLICKED};
    if msg == TDN_CREATED {
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            let _ = SetForegroundWindow(hwnd);
        }
    } else if msg == TDN_HYPERLINK_CLICKED && lparam.0 != 0 {
        let href = unsafe { PCWSTR(lparam.0 as *const u16).to_string() }.unwrap_or_default();
        if href.starts_with("https://")
            && let Err(e) = crate::toasts::open(&href)
        {
            log(format!("tray: {e}"));
        }
    }
    windows_core::HRESULT(0)
}

/// Asks whether to install the downloaded `version` now: the menu's Install item.
fn confirm_install(hwnd: HWND, version: &str) -> bool {
    let text = t::INSTALL_TEXT.with(&[("have", &crate::version::CURRENT), ("version", &version)]);
    let heading = t::INSTALL_HEADING.with(&[("version", &version)]);
    if let Some(pressed) = modern(&heading, &text, None, &[t::INSTALL.t(), t::NOT_NOW.t()]) {
        return pressed == 1;
    }
    let text = format!("{heading}\n\n{text}");
    let answer = unsafe { MessageBoxW(Some(hwnd), &HSTRING::from(text), w!("PimpMyShell"), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND) };
    answer == IDYES
}

/// The logo as the notifications show it (pms-art renders it).
const LOGO_128: &[u8] = include_bytes!("../../assets/icon/pms-128.png");

/// The app id PimpMyShell's notifications go out under, registered with its name and logo (the uninstaller removes it).
const AUMID: &str = "PimpMyShell";

/// The logo as a file (`pms-128.png` in %LOCALAPPDATA%\PimpMyShell), for notifications: Windows' and the taskbar's.
pub(crate) fn logo_file() -> Result<PathBuf, String> {
    let dir = pms_tap::data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let logo = dir.join("pms-128.png");
    if std::fs::read(&logo).ok().as_deref() != Some(LOGO_128) {
        std::fs::write(&logo, LOGO_128).map_err(|e| format!("{}: {e}", logo.display()))?;
    }
    Ok(logo)
}

/// PTV's mark as the notifications show it: what PTV tells you comes with its own logo, not PimpMyShell's.
const PTV_128: &[u8] = include_bytes!("../../assets/icon/ptv-128.png");

/// PTV's logo as a file (`ptv-128.png` in %LOCALAPPDATA%\PimpMyShell), for its notifications in the taskbar.
pub(crate) fn ptv_logo_file() -> Result<PathBuf, String> {
    let dir = pms_tap::data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let logo = dir.join("ptv-128.png");
    if std::fs::read(&logo).ok().as_deref() != Some(PTV_128) {
        std::fs::write(&logo, PTV_128).map_err(|e| format!("{}: {e}", logo.display()))?;
    }
    Ok(logo)
}

/// The pictures in PTV's own cards (the TAP's scene.rs: the planets and the ball, as pms-art's space.rs drew them), by the
/// names the TAP knows them by.
pub(crate) const PTV_ART: [(&str, &[u8]); 26] = [
    ("ptv-mercury.png", include_bytes!("../../assets/toast/ptv-mercury.png")),
    ("ptv-venus.png", include_bytes!("../../assets/toast/ptv-venus.png")),
    ("ptv-mars.png", include_bytes!("../../assets/toast/ptv-mars.png")),
    ("ptv-jupiter.png", include_bytes!("../../assets/toast/ptv-jupiter.png")),
    ("ptv-saturn.png", include_bytes!("../../assets/toast/ptv-saturn.png")),
    ("ptv-uranus.png", include_bytes!("../../assets/toast/ptv-uranus.png")),
    ("ptv-neptune.png", include_bytes!("../../assets/toast/ptv-neptune.png")),
    ("ptv-eight.png", include_bytes!("../../assets/toast/ptv-eight.png")),
    ("ptv-ball.png", include_bytes!("../../assets/toast/ptv-ball.png")),
    ("ptv-ball-00.png", include_bytes!("../../assets/toast/ptv-ball-00.png")),
    ("ptv-ball-01.png", include_bytes!("../../assets/toast/ptv-ball-01.png")),
    ("ptv-ball-02.png", include_bytes!("../../assets/toast/ptv-ball-02.png")),
    ("ptv-ball-03.png", include_bytes!("../../assets/toast/ptv-ball-03.png")),
    ("ptv-ball-04.png", include_bytes!("../../assets/toast/ptv-ball-04.png")),
    ("ptv-ball-05.png", include_bytes!("../../assets/toast/ptv-ball-05.png")),
    ("ptv-ball-06.png", include_bytes!("../../assets/toast/ptv-ball-06.png")),
    ("ptv-ball-07.png", include_bytes!("../../assets/toast/ptv-ball-07.png")),
    ("ptv-ball-08.png", include_bytes!("../../assets/toast/ptv-ball-08.png")),
    ("ptv-ball-09.png", include_bytes!("../../assets/toast/ptv-ball-09.png")),
    ("ptv-ball-10.png", include_bytes!("../../assets/toast/ptv-ball-10.png")),
    ("ptv-ball-11.png", include_bytes!("../../assets/toast/ptv-ball-11.png")),
    ("ptv-ball-12.png", include_bytes!("../../assets/toast/ptv-ball-12.png")),
    ("ptv-ball-13.png", include_bytes!("../../assets/toast/ptv-ball-13.png")),
    ("ptv-ball-14.png", include_bytes!("../../assets/toast/ptv-ball-14.png")),
    ("ptv-ball-15.png", include_bytes!("../../assets/toast/ptv-ball-15.png")),
    ("ptv-station.png", include_bytes!("../../assets/toast/ptv-station.png")),
];

/// Puts those pictures in %LOCALAPPDATA%\PimpMyShell, where the TAP shows them from: each only if it isn't there as it
/// should be. A card that's short of one is still a card, without it.
pub(crate) fn ptv_art() {
    lay_out(&PTV_ART);
}

/// Channel 3's crab, in every pose he has out on the taskbar (pms-art's crab.rs draws it, pms-tap's shows it).
pub(crate) fn crab_art() {
    lay_out(&[("crab-walk.png", include_bytes!("../../assets/toast/crab-walk.png"))]);
}

/// The meter reader, from there too (pms-art's reader.rs draws him, pms-tap's crab.rs walks him).
pub(crate) fn reader_art() {
    lay_out(&[("reader-walk.png", include_bytes!("../../assets/toast/reader-walk.png"))]);
}

/// The moth that's sold on H$N, in every pose it has out on the taskbar (pms-art's moth.rs draws it, pms-tap's shows it).
pub(crate) fn bug_art() {
    lay_out(&[("one-bug.png", include_bytes!("../../assets/toast/one-bug.png"))]);
}

/// Upgrayedd and his plate, as files, for his card (pms-art's upgrayedd.rs draws them).
pub(crate) fn upgrayedd_art() -> [PathBuf; 2] {
    const ART: [(&str, &[u8]); 2] = [("upgrayedd.png", include_bytes!("../../assets/toast/upgrayedd.png")), ("upgrayedd-plate.png", include_bytes!("../../assets/toast/upgrayedd-plate.png"))];
    lay_out(&ART);
    ART.map(|(name, _)| pms_tap::data_dir().join(name))
}

fn lay_out(art: &[(&str, &[u8])]) {
    let dir = pms_tap::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    for (name, bytes) in art {
        let file = dir.join(name);
        if std::fs::read(&file).ok().as_deref() != Some(*bytes)
            && let Err(e) = std::fs::write(&file, bytes)
        {
            crate::log(format!("{}: {e}", file.display()));
        }
    }
}

pub(crate) fn toast(title: &str, text: &str) -> Result<(), String> {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    let logo = logo_file()?.display().to_string();
    let key = HSTRING::from(format!(r"Software\Classes\AppUserModelId\{AUMID}"));
    for (name, value) in [("DisplayName", "PimpMyShell"), ("IconUri", logo.as_str())] {
        let value: Vec<u16> = value.encode_utf16().chain([0]).collect();
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, &HSTRING::from(name), REG_SZ.0, Some(value.as_ptr().cast()), (value.len() * 2) as u32) }
            .ok()
            .map_err(|e| format!("registering the notifications' {name}: {e}"))?;
    }
    let escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let xml = format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text><image placement="appLogoOverride" src="{}"/></binding></visual></toast>"#,
        escape(title),
        escape(text),
        escape(&logo),
    );
    let show = || -> windows_core::Result<()> {
        let doc = XmlDocument::new()?;
        doc.LoadXml(&HSTRING::from(xml.as_str()))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&ToastNotification::CreateToastNotification(&doc)?)
    };
    show().map_err(|e| e.message())
}

fn shared() -> &'static Shared {
    SHARED.get().expect("tray started")
}

/// The keys that open Twaterama from anywhere, put it away and bring it back, as the settings have them (`[twatch] twaterama_key`): registered
/// again by the tray's window if they've changed.
pub(crate) fn twaterama_keys(keys: &str) {
    let Ok(mut kept) = RAMA_KEYS_ARE.lock() else { return };
    if *kept != keys {
        *kept = keys.to_string();
        drop(kept);
        if SHARED.get().is_some() {
            post(WM_KEYS);
        }
    }
}

/// Whether `text` is keys that can be taken from anywhere, as `keys_of` reads them: what the settings check.
pub(crate) fn keys_ok(text: &str) -> bool {
    keys_of(text).is_some()
}

/// What `text` says the keys are ("Ctrl+Alt+T"): the modifiers, at least one, and a letter, a digit or F1 to F12.
fn keys_of(text: &str) -> Option<(windows::Win32::UI::Input::KeyboardAndMouse::HOT_KEY_MODIFIERS, u32)> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN};
    let mut parts: Vec<String> = text.split('+').map(|p| p.trim().to_ascii_lowercase()).collect();
    let key = parts.pop()?;
    let mut mods = HOT_KEY_MODIFIERS(0);
    for p in parts {
        mods |= match p.as_str() {
            "ctrl" | "control" => MOD_CONTROL,
            "alt" => MOD_ALT,
            "shift" => MOD_SHIFT,
            "win" | "windows" => MOD_WIN,
            _ => return None,
        };
    }
    let vk = match key.as_bytes() {
        [c] if c.is_ascii_alphanumeric() => u32::from(c.to_ascii_uppercase()),
        [b'f', n @ ..] => match std::str::from_utf8(n).ok()?.parse::<u32>().ok()? {
            n @ 1..=12 => 0x6F + n,
            _ => return None,
        },
        _ => return None,
    };
    (mods.0 != 0).then_some((mods, vk))
}

/// Twaterama's keys registered for `hwnd` as they're to be, instead of as they were.
fn register_keys(hwnd: HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
    let _ = unsafe { UnregisterHotKey(Some(hwnd), RAMA_KEYS) };
    let text = RAMA_KEYS_ARE.lock().map(|k| k.clone()).unwrap_or_default();
    if text.trim().is_empty() {
        return;
    }
    match keys_of(&text) {
        Some((mods, vk)) => {
            if let Err(e) = unsafe { RegisterHotKey(Some(hwnd), RAMA_KEYS, mods | MOD_NOREPEAT, vk) } {
                log(format!("tray: Twaterama's keys {text} couldn't be had, another program may have them ({e})"));
            }
        }
        None => log(format!("tray: Twaterama's keys `{text}` aren't keys it knows")),
    }
}

fn post(msg: u32) {
    let hwnd = *shared().hwnd.lock().unwrap();
    if hwnd != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0)) };
    }
}

pub(crate) fn queue(c: Command) {
    let s = shared();
    s.queued.lock().unwrap().push(c);
    let _ = unsafe { SetEvent(HANDLE(s.wake as *mut _)) };
}

fn wide<const N: usize>(s: &str) -> [u16; N] {
    let mut out = [0u16; N];
    for (o, c) in out.iter_mut().zip(s.encode_utf16().take(N - 1)) {
        *o = c;
    }
    out
}

fn tooltip() -> String {
    let s = shared().state.lock().unwrap();
    match (&s.benched, s.paused) {
        (Some(_), _) => t::TIP_STOPPED.t().into(),
        (None, true) => t::TIP_PAUSED.t().into(),
        (None, false) => "PimpMyShell".into(),
    }
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: ICON_ID, ..Default::default() }
}

fn add_icon(hwnd: HWND, icon: HICON) {
    let mut data = icon_data(hwnd);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = icon;
    data.szTip = wide(&tooltip());
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
            log("tray: the shell didn't take the icon (no taskbar yet?)");
            return;
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
    }
}

fn run() {
    let class = w!("PimpMyShellTray");
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: class, ..Default::default() };
    unsafe { RegisterClassW(&wc) };
    // A top-level window (not message-only), hidden: message-only windows don't get the TaskbarCreated broadcast.
    let hwnd = match unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("PimpMyShell"), WINDOW_STYLE(0), 0, 0, 0, 0, None, None, None, None) } {
        Ok(h) => h,
        Err(e) => return log(format!("tray: no window: {e}")),
    };
    *shared().hwnd.lock().unwrap() = hwnd.0 as isize;
    add_icon(hwnd, icon());
    register_keys(hwnd);
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// How many pixels a small icon is where the taskbar is. The daemon isn't DPI-aware (its windows are Windows' own dialogs),
/// so Windows tells it 16 whatever the display's scale, and Explorer stretched the 16 it was given to 24 or 32: a blur at
/// 150% and 200%. Asked as a thread that is aware, for the moment of asking, it's told what the taskbar's display has.
fn small_icon_side() -> i32 {
    use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi, SetThreadDpiAwarenessContext};
    unsafe {
        let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let dpi = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok().map(|taskbar| GetDpiForWindow(taskbar)).filter(|dpi| *dpi > 0).unwrap_or_else(|| GetDpiForSystem());
        let side = GetSystemMetricsForDpi(SM_CXSMICON, dpi);
        if !before.0.is_null() {
            SetThreadDpiAwarenessContext(before);
        }
        side.max(16)
    }
}

/// The side the tray's icon was last made at: for telling when the display's scale has changed.
static ICON_SIDE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// The logo, at the small-icon size where the taskbar is, from the exe's own icon (the build puts assets/icon/pms.ico in it,
/// with a picture for each size from 16 to 256: Windows takes the nearest). Made again when that size changes.
fn icon() -> HICON {
    static ICON: Mutex<(i32, isize)> = Mutex::new((0, 0));
    let side = small_icon_side();
    let mut kept = ICON.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if kept.0 != side {
        let module = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(PCWSTR::null()) }.unwrap_or_default();
        // Resource number 1: the icon group pms-res writes.
        let handle = unsafe { LoadImageW(Some(module.into()), PCWSTR(std::ptr::without_provenance(1)), IMAGE_ICON, side, side, LR_DEFAULTCOLOR) };
        if kept.1 != 0 {
            let _ = unsafe { DestroyIcon(HICON(kept.1 as *mut _)) };
        }
        *kept = (side, handle.map_or(0, |h| h.0 as isize));
        log(format!("tray: its icon is {side} px a side"));
    }
    ICON_SIDE.store(side, std::sync::atomic::Ordering::Relaxed);
    HICON(kept.1 as *mut _)
}

extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();
    let created = *TASKBAR_CREATED.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    match msg {
        _ if msg == created && created != 0 => {
            // Explorer (re)started: its notification area knows nothing of us.
            add_icon(hwnd, icon());
            LRESULT(0)
        }
        WM_TRAY => {
            match (lparam.0 & 0xFFFF) as u32 {
                NIN_SELECT | NIN_KEYSELECT => open_settings(),
                WM_CONTEXTMENU => menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        // The display's changed (its scale, or which one the taskbar's on): the icon at its new size, if that's another.
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE if small_icon_side() != ICON_SIDE.load(std::sync::atomic::Ordering::Relaxed) => {
            let mut data = icon_data(hwnd);
            data.uFlags = NIF_ICON;
            data.hIcon = icon();
            let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
            LRESULT(0)
        }
        WM_KEYS => {
            register_keys(hwnd);
            LRESULT(0)
        }
        WM_INSTALL => {
            let offer = shared().state.lock().unwrap().update.clone();
            take_offer(hwnd, offer);
            LRESULT(0)
        }
        // Twaterama's keys: whatever's in front, it opens, or it's put away or brought back. The keys were this process's, so it may come forward.
        WM_HOTKEY if wparam.0 == RAMA_KEYS as usize => {
            crate::twatch::twaterama();
            LRESULT(0)
        }
        WM_STATE => {
            let mut data = icon_data(hwnd);
            data.uFlags = NIF_TIP | NIF_SHOWTIP;
            data.szTip = wide(&tooltip());
            let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
            LRESULT(0)
        }
        WM_ENDSESSION if wparam.0 != 0 => {
            // A sign-out or a shutdown: the process is ended once this returns, with no stop of its own. The banners go back to
            // Windows now (the next start would, but sign-out can be the last of it), and the run marker says it wasn't a crash.
            let why = if lparam.0 as u32 & ENDSESSION_LOGOFF != 0 { "a sign-out" } else { "a shutdown or restart" };
            log(format!("Windows is ending the session ({why}): banners back to Windows"));
            crate::toasts::Banners::load().restore();
            crate::lastrun::ended();
            LRESULT(0)
        }
        WM_BALLOON => {
            if let Some((title, text)) = shared().balloon.lock().unwrap().take() {
                let mut data = icon_data(hwnd);
                data.uFlags = NIF_INFO;
                data.szInfoTitle = wide(&title);
                data.szInfo = wide(&text);
                data.dwInfoFlags = NIIF_WARNING;
                let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// What can go on the taskbar from the menu: the microwave (`out`: it's there), a TV, a Twatch TV beside one that's there, and what ships
/// and was taken off (`gone`, by label). `config`: None if the settings don't load.
fn add_menu(config: Option<&Config>, out: bool, gone: &[String]) -> Option<HMENU> {
    let menu = unsafe { CreatePopupMenu() }.ok()?;
    let item = |flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
        let text = HSTRING::from(text);
        let _ = unsafe { AppendMenuW(menu, flags, id, &text) };
    };
    item(MF_STRING | if out { MF_CHECKED } else { MF_UNCHECKED }, ID_MICROWAVE, t::ADD_MICROWAVE.t());
    if let Some(config) = config {
        item(MF_STRING, ID_ADD_TV, if crate::tv::sets(config) == 0 { t::ADD_A_TV.t() } else { t::ADD_ANOTHER_TV.t() });
        if crate::twatch::has_set(config) {
            item(MF_STRING, ID_ADD_TWATCH, t::ADD_ANOTHER_TWATCH.t());
        }
    }
    if !gone.is_empty() {
        item(MF_SEPARATOR, 0, "");
        for (n, label) in gone.iter().enumerate() {
            // An & in a label's an &, not a key to press.
            item(MF_STRING, ID_PUT_BACK + n, &label.replace('&', "&&"));
        }
    }
    Some(menu)
}

fn menu(hwnd: HWND) {
    let state = shared().state.lock().unwrap().clone();
    let autostart = crate::daemon::autostart(&["status".into()]).is_ok_and(|s| s.starts_with("at logon"));
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
    let status = match (&state.benched, state.paused) {
        (Some(why), _) => t::STOPPED.with(&[("why", why)]),
        (None, true) => t::PAUSED.t().into(),
        (None, false) => format!("PimpMyShell {}", crate::version::CURRENT),
    };
    let item = |flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
        let text = HSTRING::from(text);
        let _ = unsafe { AppendMenuW(menu, flags, id, &text) };
    };
    let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
    item(MF_STRING | MF_GRAYED, 0, &status);
    item(MF_SEPARATOR, 0, "");
    item(MF_STRING, ID_SETTINGS, t::SETTINGS.t());
    if state.benched.is_some() {
        item(MF_STRING, ID_RETRY, t::RETRY.t());
    } else {
        item(MF_STRING | check(state.paused), ID_PAUSE, t::PAUSE.t());
    }
    let config = crate::config::load(&shared().config).ok();
    let gone = config.as_ref().map(crate::config::taken_off).unwrap_or_default();
    // This menu's from now on: it goes with it.
    if state.benched.is_none()
        && let Some(add) = add_menu(config.as_ref(), crate::microwave::out(), &gone)
    {
        item(MF_POPUP, add.0 as usize, t::ADD_WIDGET.t());
    }
    item(MF_STRING | check(autostart), ID_AUTOSTART, t::AUTOSTART.t());
    match &state.update {
        Some(Offer { version, ready: true }) => item(MF_STRING, ID_UPDATE, &t::INSTALL_ITEM.with(&[("version", version)])),
        Some(Offer { version, ready: false }) => item(MF_STRING, ID_UPDATE, &t::AVAILABLE_ITEM.with(&[("version", version)])),
        None => item(MF_STRING, ID_CHECK, t::CHECK.t()),
    }
    item(MF_STRING, ID_LOG, t::LOG.t());
    item(MF_STRING, ID_REPORT, t::REPORT.t());
    item(MF_SEPARATOR, 0, "");
    item(MF_STRING, ID_EXIT, t::EXIT.t());
    let _ = unsafe { SetMenuDefaultItem(menu, ID_SETTINGS as u32, 0) };
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&mut at) };
    // The menu closes on a click elsewhere only if its window is in front.
    let _ = unsafe { SetForegroundWindow(hwnd) };
    let picked = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, at.x, at.y, Some(0), hwnd, None) }.0 as usize;
    let _ = unsafe { PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0)) };
    let _ = unsafe { DestroyMenu(menu) };
    match picked {
        ID_SETTINGS => open_settings(),
        ID_PAUSE => queue(Command::TogglePause),
        ID_RETRY => queue(Command::Retry),
        ID_MICROWAVE => queue(Command::Microwave),
        ID_ADD_TV => queue(Command::AddTv),
        ID_ADD_TWATCH => queue(Command::AddTwatchTv),
        n if n >= ID_PUT_BACK => {
            if let Some(label) = gone.into_iter().nth(n - ID_PUT_BACK) {
                queue(Command::PutBack(label));
            }
        }
        ID_AUTOSTART => {
            let args = if autostart { vec!["off".to_string()] } else { vec!["on".to_string(), shared().config.display().to_string()] };
            match crate::daemon::autostart(&args) {
                Ok(m) => log(format!("tray: {m}")),
                Err(e) => log(format!("tray: start at sign-in: {e}")),
            }
        }
        ID_CHECK => queue(Command::CheckUpdate),
        ID_UPDATE => take_offer(hwnd, state.update),
        ID_LOG => spawn("notepad.exe", &[pms_tap::logfile::Log::Daemon.path().into_os_string()]),
        ID_REPORT => queue(Command::SaveReport),
        ID_EXIT => {
            crate::stuck::exit_asked();
            queue(Command::Exit);
        }
        _ => {}
    }
}

/// The version there is, picked: installed, once that's been said yes to, or its page, where this copy can't.
fn take_offer(hwnd: HWND, offer: Option<Offer>) {
    match offer {
        Some(Offer { version, ready: true }) => {
            if confirm_install(hwnd, &version) {
                queue(Command::InstallUpdate(version));
            }
        }
        Some(Offer { version, ready: false }) => spawn("explorer.exe", &[crate::update::release_page(&version).into()]),
        None => {}
    }
}

/// The same, from its card: asked on the tray's own thread, as the question waits.
pub(crate) fn ask_to_install() {
    post(WM_INSTALL);
}

fn open_settings() {
    match std::env::current_exe().map(|e| e.with_file_name("pms-gui.exe")) {
        Ok(gui) => spawn(&gui.display().to_string(), &[shared().config.clone().into_os_string()]),
        Err(e) => log(format!("tray: {e}")),
    }
}

/// The settings, on `page`.
pub(crate) fn open_settings_on(page: &str) {
    match std::env::current_exe().map(|e| e.with_file_name("pms-gui.exe")) {
        Ok(gui) => spawn(&gui.display().to_string(), &[format!("--page={page}").into(), shared().config.clone().into_os_string()]),
        Err(e) => log(format!("tray: {e}")),
    }
}

fn spawn(exe: &str, args: &[std::ffi::OsString]) {
    if let Err(e) = pms_spawn::apart(|| std::process::Command::new(exe).args(args).spawn()) {
        log(format!("tray: couldn't start {exe}: {e}"));
    }
}

// ---------------------------------------------------------------------------------------------
// Pinning the icon on its first start (Nagare does the same): explorer keeps a key per icon under
// NotifyIconSettings, holding the exe's path, and shows those whose IsPromoted is 1. The key appears
// once explorer has seen the icon, so look for it for a while.

const ICONS: PCWSTR = w!(r"Control Panel\NotifyIconSettings");

fn pin() {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.display().to_string().to_lowercase();
    // A version that installed itself: what ran before it, a version or the installed one.
    let place = crate::versions::Place::here();
    let before = place.filter(|p| Path::new(&exe).parent() != Some(Path::new(&p.base.display().to_string().to_lowercase()))).map(|p| p.folder(p.state().unwrap_or_default().previous.as_deref()).join("pmsd.exe").display().to_string().to_lowercase());
    let list = pms_tap::data_dir().join(PINNED);
    let pinned = std::fs::read_to_string(&list).unwrap_or_default();
    if pinned.lines().any(|l| l == exe) {
        return;
    }
    for _ in 0..40 {
        std::thread::sleep(Duration::from_secs(3));
        match promote(&exe, before.as_deref()) {
            Some(Ok(())) => {
                let _ = std::fs::create_dir_all(pms_tap::data_dir());
                let _ = std::fs::write(&list, format!("{pinned}{exe}\n"));
                return log("tray: put the icon on the taskbar (first start of this copy)");
            }
            Some(Err(e)) => return log(format!("tray: couldn't put the icon on the taskbar: {e}")),
            None => {}
        }
    }
}

/// The icons explorer keeps, each its key, its exe's path in small letters, and whether it's on the taskbar, if that's been chosen.
fn icons() -> Result<Vec<(HSTRING, String, Option<u32>)>, String> {
    let mut root = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, ICONS, Some(0), KEY_READ, &mut root) }.is_err() {
        return Err("no NotifyIconSettings".into());
    }
    let mut found = Vec::new();
    for i in 0.. {
        let mut name = [0u16; 64];
        let mut len = name.len() as u32;
        if unsafe { RegEnumKeyExW(root, i, Some(windows_core::PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None) }.is_err() {
            break;
        }
        let sub = HSTRING::from_wide(&name[..len as usize]);
        let mut path = [0u16; 512];
        let mut size = (path.len() * 2) as u32;
        let read = unsafe { RegGetValueW(root, &sub, w!("ExecutablePath"), RRF_RT_REG_SZ, None, Some(path.as_mut_ptr().cast()), Some(&mut size)) };
        if read.is_err() {
            continue;
        }
        let path = String::from_utf16_lossy(&path[..(size as usize / 2).saturating_sub(1)]).to_lowercase();
        let (mut promoted, mut size) = (0u32, 4u32);
        let chose = unsafe { RegGetValueW(root, &sub, w!("IsPromoted"), RRF_RT_REG_DWORD, None, Some((&mut promoted as *mut u32).cast()), Some(&mut size)) }.is_ok();
        found.push((sub, path, chose.then_some(promoted)));
    }
    let _ = unsafe { RegCloseKey(root) };
    Ok(found)
}

/// What a new icon of `exe`'s starts as, where nobody's chosen: on the taskbar; or, for a version that installed itself, as the one
/// that ran before it was, `before` being its exe. Windows goes by the exe's path, so it takes each version for another program.
fn starts_as(icons: &[(HSTRING, String, Option<u32>)], before: Option<&str>) -> u32 {
    before.and_then(|b| icons.iter().find(|(_, path, _)| path == b)?.2).unwrap_or(1)
}

/// Puts the icon whose key names `exe` on the taskbar, or leaves it off as `before`'s was, unless the user already chose. None while
/// explorer has no key for it.
fn promote(exe: &str, before: Option<&str>) -> Option<Result<(), String>> {
    let icons = match icons() {
        Ok(icons) => icons,
        Err(e) => return Some(Err(e)),
    };
    let (sub, _, chose) = icons.iter().find(|(_, path, _)| path == exe)?;
    if chose.is_some() {
        return Some(Ok(()));
    }
    let value = starts_as(&icons, before).to_le_bytes();
    let key = HSTRING::from(format!("{}\\{sub}", unsafe { ICONS.display() }));
    Some(unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, w!("IsPromoted"), REG_DWORD.0, Some(value.as_ptr().cast()), 4) }.ok().map_err(|e| e.to_string()))
}

/// Takes away what explorer keeps of the icons of versions that are gone, under `versions`, the folder they were in: Windows' settings
/// would list a PimpMyShell for each.
pub fn forget_icons(versions: &Path) {
    let folder = format!("{}\\", versions.display()).to_lowercase();
    for (sub, path, _) in icons().unwrap_or_default() {
        if path.starts_with(&folder) && path.ends_with("\\pmsd.exe") && matches!(Path::new(&path).try_exists(), Ok(false)) {
            let key = HSTRING::from(format!("{}\\{sub}", unsafe { ICONS.display() }));
            let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, &key) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuItemID, GetMenuStringW, MF_BYPOSITION};

    #[test]
    fn a_new_versions_icon_is_where_the_last_ones_was() {
        let icon = |path: &str, chose| (HSTRING::from("1"), path.to_string(), chose);
        let icons = [icon("c:\\pms\\pmsd.exe", Some(0)), icon("c:\\pms\\versions\\0.1.14\\pmsd.exe", Some(1)), icon("c:\\other.exe", None)];
        assert_eq!(starts_as(&icons, None), 1);
        assert_eq!(starts_as(&icons, Some("c:\\pms\\pmsd.exe")), 0);
        assert_eq!(starts_as(&icons, Some("c:\\pms\\versions\\0.1.14\\pmsd.exe")), 1);
        // One that never had an icon, or nobody chose for: as any new one.
        assert_eq!(starts_as(&icons, Some("c:\\other.exe")), 1);
        assert_eq!(starts_as(&icons, Some("c:\\gone.exe")), 1);
    }

    #[test]
    fn what_can_go_on_the_taskbar_is_in_the_menu() {
        let items = |config: Option<&Config>, gone: &[String]| -> Vec<(u32, String)> {
            let menu = add_menu(config, false, gone).unwrap();
            let all = (0..unsafe { GetMenuItemCount(Some(menu)) })
                .map(|at| {
                    let mut text = [0u16; 128];
                    let n = unsafe { GetMenuStringW(menu, at as u32, Some(&mut text), MF_BYPOSITION) } as usize;
                    (unsafe { GetMenuItemID(menu, at) }, String::from_utf16_lossy(&text[..n]))
                })
                .collect();
            let _ = unsafe { DestroyMenu(menu) };
            all
        };
        let ids = |all: &[(u32, String)]| all.iter().map(|(id, _)| *id as usize).collect::<Vec<_>>();
        // As it ships: a TV's there, no Twatch TV, and nothing's gone.
        let mut config = crate::config::parse(crate::config::EXAMPLE).unwrap();
        assert_eq!(ids(&items(Some(&config), &[])), [ID_MICROWAVE, ID_ADD_TV]);
        // Two taken off, in the order they ship in, each by its name; and settings that don't load have only what isn't in them.
        config.meters.retain(|m| m.label != "RAM" && m.label != "GPU");
        let gone = crate::config::taken_off(&config);
        let all = items(Some(&config), &gone);
        assert_eq!(ids(&all), [ID_MICROWAVE, ID_ADD_TV, 0, ID_PUT_BACK, ID_PUT_BACK + 1]);
        assert_eq!((all[3].1.as_str(), all[4].1.as_str()), ("RAM", "GPU"));
        assert_eq!(items(Some(&config), &["R&D".into()])[3].1, "R&&D");
        assert_eq!(ids(&items(None, &[])), [ID_MICROWAVE]);
    }
    use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN};

    #[test]
    fn twaterama_s_keys_read_as_written() {
        assert_eq!(keys_of("Ctrl+Alt+T"), Some((MOD_CONTROL | MOD_ALT, u32::from(b'T'))));
        assert_eq!(keys_of(" win + shift + f11 "), Some((MOD_WIN | MOD_SHIFT, 0x7A)));
        assert_eq!(keys_of("Control+1"), Some((MOD_CONTROL, u32::from(b'1'))));
        // A key on its own would take it from every program; and what isn't a key isn't one.
        for wrong in ["T", "Ctrl+", "Ctrl+Alt+Tab", "Hyper+T", "Ctrl+F13", ""] {
            assert_eq!(keys_of(wrong), None, "{wrong}");
        }
    }
}
