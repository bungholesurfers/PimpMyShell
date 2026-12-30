//! Where in-taskbar toasts come from, how the native banners get out of the way, and how a
//! click on our card reaches the app.
//!
//! Source: `UserNotificationListener` (works unpackaged once "let apps access your
//! notifications" allows it) tells us a toast arrived; its change event needs package identity,
//! so we poll - the database, cheaply, asking the listener (which costs WpnUserService plenty)
//! only when that changes. It only exposes text, so the full toast XML (images, buttons, launch arguments)
//! comes from the notification platform's own database, `wpndatabase.db`, by the same id.
//!
//! Kinds: modern toasts, Windows' system toasts and the legacy tray balloons (`Shell_NotifyIcon`
//! `NIF_INFO`, `IUserNotification`, which Explorer turns into toasts filed under a made-up
//! `NotifyIconGeneratedAumid_<hash>`) all reach the listener alike.
//!
//! Banners: each app's `HKCU\...\Notifications\Settings\<AUMID>` takes `ShowBanner=0` live,
//! which keeps the notification (center, listener) but drops the popup - also when set before the
//! app's first notification, on a key we create. We set it for apps that have notified and, ahead
//! of time, for every app that could (`notifiers`), write down what we changed in `banners.txt`
//! *before* changing it, and put it all back on `restore` (daemon stop, `[toasts]` removed, or the
//! next start after a crash). An app missed ahead of time (installed since the last scan, or with
//! neither a Start entry nor a registered id, like a tray icon's first balloon, whose id doesn't
//! exist until then) still pops natively once.
//!
//! Activation mirrors what Windows does for a click: the app's COM activator
//! (`INotificationActivationCallback`, registered as `CustomActivator` or in a packaged app's
//! manifest) gets the launch/button arguments; protocol actions open their URI; packaged apps
//! without an activator are launched with the arguments; for other apps without one the
//! notification center opens.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use windows::Data::Xml::Dom::{XmlDocument, XmlElement};
use windows::Foundation::Size;
use windows::Storage::Streams::DataReader;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CLSIDFromString, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent};
use windows::Win32::UI::Notifications::INotificationActivationCallback;
use windows::Win32::UI::Shell::{
    AO_NONE, ASSOCF_NONE, ASSOCSTR_EXECUTABLE, ApplicationActivationManager, AssocQueryStringW, IApplicationActivationManager, IShellItem2, IShellItemImageFactory, QUNS_ACCEPTS_NOTIFICATIONS,
    SHCreateItemFromParsingName, SHLoadIndirectString, SHQueryUserNotificationState, SIIGBF_ICONONLY, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::Win32::Foundation::PROPERTYKEY;
use windows_core::{GUID, HSTRING, PCWSTR, w};

use pms_tap::data_dir;

use crate::notices::Sample;

const SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";

fn e(err: windows_core::Error) -> String {
    err.to_string()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Activation {
    /// Foreground or background: the app's activator gets the arguments.
    App,
    /// Arguments are a URI to open.
    Protocol,
    /// The system `dismiss` action: just remove the notification.
    Dismiss,
}

impl Activation {
    fn parse(activation_type: &str, args: &str) -> Option<Activation> {
        match activation_type {
            "protocol" => Some(Activation::Protocol),
            "system" if args == "dismiss" => Some(Activation::Dismiss),
            // snooze needs its selection box; we can't offer that.
            "system" => None,
            _ => Some(Activation::App),
        }
    }
}

pub struct Action {
    pub label: String,
    pub args: String,
    pub kind: Activation,
}

pub struct Incoming {
    pub id: u32,
    pub aumid: String,
    pub app: String,
    pub attribution: String,
    pub title: String,
    pub body: String,
    pub icon: Option<PathBuf>,
    pub logo: Option<PathBuf>,
    pub circle: bool,
    pub image: Option<PathBuf>,
    /// What clicking the card does.
    pub launch: (String, Activation),
    pub actions: Vec<Action>,
    /// 0..1, or negative for indeterminate.
    pub progress: Option<f64>,
    /// `duration="long"`: Windows' long time on screen.
    pub long: bool,
    /// A kind Windows keeps on screen until it's answered (see `stays`): no time limit.
    pub sticky: bool,
    /// How many more came from the same app while this waited, which this card stands for (they stay in the notification
    /// center): a flood of them is a few cards, not one each.
    pub more: u32,
    /// Packaged apps resolve ms-appx/ms-appdata URIs and activators through their package.
    package: Option<Package>,
    /// A card of PTV's own (notices.rs): it may have a style of its own (`[toasts] ptv_style`).
    pub ptv: bool,
    /// And which of PTV's own cards it comes on, if it's one that has one (`Notice::scene`).
    pub scene: Option<&'static str>,
    /// A sample card (`Incoming::sample`): it looks as its kind does, whatever styles the settings give cards.
    pub sample: Option<Sample>,
}

#[derive(Clone)]
struct Package {
    family: String,
    installed: PathBuf,
}

impl Incoming {
    /// A card of PimpMyShell's own (notices.rs), under its name and logo, up for Windows' long time.
    pub fn own(id: u32, title: &str, body: &str, logo: Option<PathBuf>) -> Incoming {
        Incoming {
            id,
            aumid: String::new(),
            app: "PimpMyShell".into(),
            attribution: String::new(),
            title: title.into(),
            body: body.into(),
            icon: None,
            logo,
            circle: false,
            image: None,
            launch: (String::new(), Activation::App),
            actions: Vec::new(),
            progress: None,
            long: true,
            sticky: false,
            more: 0,
            package: None,
            ptv: false,
            scene: None,
            sample: None,
        }
    }

    /// A sample card of `kind` (the settings' Test buttons): a card of our own, so that a click on it opens nothing and it never
    /// waits its turn, with PTV's name on PTV's; up for the toasts' usual time (`[toasts] duration_ms`), PTV's for the real
    /// news's (`ptv_went_ms`, `ptv_flushed_ms`).
    pub fn sample(kind: Sample, logo: Option<PathBuf>) -> Incoming {
        let (title, body) = kind.words();
        let app = if kind.ptv() { "PTV".into() } else { "PimpMyShell".to_string() };
        Incoming { app, long: false, ptv: kind.ptv(), sample: Some(kind), ..Incoming::own(kind.id(), &title, &body, logo) }
    }

    /// Which of PTV's two cards this is, sample or real (by the card of PTV's own it comes on): None for any other.
    pub fn ptv_kind(&self) -> Option<Sample> {
        let of_scene = || Sample::ALL.into_iter().find(|kind| kind.ptv() && self.scene == Some(kind.style()));
        self.sample.filter(|kind| kind.ptv()).or_else(|| of_scene().filter(|_| self.ptv))
    }

    /// A notification from `aumid`, for tests: nothing on it but that.
    #[cfg(test)]
    pub fn test(id: u32, aumid: &str) -> Incoming {
        Incoming { aumid: aumid.into(), app: aumid.into(), long: false, logo: None, ..Incoming::own(id, "", "", None) }
    }

    /// `toast show` arguments for the TAP.
    /// `toast show` for this card, over `ms` (0: it has no time limit).
    pub fn command(&self, ms: u32, style: &str, rings: u8, sky: Option<&str>, asks: &[String]) -> String {
        let q = crate::quote;
        let path = |p: &Option<PathBuf>| p.as_ref().map_or(String::new(), |p| p.display().to_string());
        // The ones it stands for are said where the app's own small print goes, after it.
        let attribution = match (self.more, self.attribution.is_empty()) {
            (0, _) => self.attribution.clone(),
            (more, true) => crate::lang::toasts::MORE.with(&[("n", &more)]),
            (more, false) => format!("{} \u{b7} {}", self.attribution, crate::lang::toasts::MORE.with(&[("n", &more)])),
        };
        let mut fields = vec![
            format!("id={}", self.id),
            format!("ms={ms}"),
            format!("app={}", self.app),
            format!("attribution={attribution}"),
            format!("title={}", self.title),
            format!("body={}", self.body),
            format!("icon={}", path(&self.icon)),
            format!("logo={}", path(&self.logo)),
            format!("image={}", path(&self.image)),
            format!("circle={}", self.circle as u8),
        ];
        fields.extend(self.progress.map(|p| format!("progress={p}")));
        fields.extend((!style.is_empty()).then(|| format!("style={style}")));
        // PTV's own cards: the planets in their sky, if it's known which are up.
        fields.extend(sky.filter(|_| style.starts_with("ptv-")).map(|sky| format!("sky={sky}")));
        // A pimped card's rings, where the settings have them any other way than the TAP would by itself.
        fields.extend((style == "pimped" && rings != 1).then(|| format!("rings={rings}")));
        fields.extend(asks.iter().map(|a| format!("ask={a}")));
        fields.extend(self.actions.iter().map(|a| format!("b={}", a.label)));
        std::iter::once("toast show".to_string()).chain(fields.iter().map(|f| q(f))).collect::<Vec<_>>().join(" ")
    }
}

pub struct Listener {
    inner: UserNotificationListener,
    seen: HashSet<u32>,
    /// Per AUMID: display name and icon, looked up once.
    apps: HashMap<String, (String, Option<PathBuf>)>,
    /// What the database said was in the notification center when the listener was last asked, and when that was.
    mark: Option<Mark>,
    asked: Option<std::time::Instant>,
    db: Db,
    /// What's arrived is found in the database alone, and Windows' listener never asked (`[toasts] source = "database"`).
    from_database: bool,
    /// Each packaged app's package, looked up once (the listener gives it with the notification; the database doesn't).
    packages: HashMap<String, Option<Package>>,
    /// How many asks in a row have failed, and until when nothing's asked for it.
    failures: u32,
    wait_until: Option<std::time::Instant>,
    /// When Windows was last asked whether notifications may be read, and that the database couldn't be read has been said.
    allowed_at: Option<std::time::Instant>,
    said_unreadable: bool,
    /// How many times `seen` was made anew.
    looks: u64,
}

/// How many notifications have arrived since the daemon started: for what watches Windows' notification service (leaks.rs)
/// to say how many came while it was busy.
pub(crate) static ARRIVED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// What's in the notification center, going by the notification platform's database: the newest toast's id, how many
/// toasts it holds, and the order of the last one. A toast arriving or leaving changes it; a tile or a badge (they're in
/// the same table) doesn't.
type Mark = (i64, i64, i64);

/// How often Windows is asked while the database can't be read, which leaves no telling whether anything changed: not at
/// every look, which is what once had WpnUserService writing without end.
const UNREADABLE_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// How long nothing's asked after so many asks in a row have failed: a service that's unwell isn't helped by being asked
/// twice a second.
fn backoff(failures: u32) -> std::time::Duration {
    std::time::Duration::from_secs((1u64 << failures.clamp(1, 6)).min(60))
}

/// Now, as the database counts time: 100-nanosecond steps since 1601.
fn filetime_now() -> i64 {
    let since_1970 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() / 100);
    (since_1970 + 116_444_736_000_000_000) as i64
}

/// How long the listener goes unasked while the database says nothing changed: in case it says so wrongly.
const RECHECK: std::time::Duration = std::time::Duration::from_secs(30);

/// The notification platform's database, kept open between asks: opening it costs about 25 times what the query does
/// (4.79 M cycles against 0.19 M), and it's asked twice a second. It's in WAL mode, so each statement
/// sees what was committed before it, and a connection between statements holds no read transaction that would stand in the
/// way of the service's checkpoints. Dropped on any error, and opened again at the next ask.
struct Db {
    path: Option<PathBuf>,
    conn: Option<rusqlite::Connection>,
    /// Why the last ask failed, until it's been taken to be said.
    error: Option<String>,
}

impl Db {
    fn new() -> Db {
        let path = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(r"Microsoft\Windows\Notifications\wpndatabase.db"));
        Db { path, conn: None, error: None }
    }

    fn ask<T>(&mut self, f: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>) -> Result<T, String> {
        let db = match &mut self.conn {
            Some(db) => db,
            None => {
                let path = self.path.as_ref().ok_or("no LOCALAPPDATA")?;
                let opened = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| e.to_string());
                if let Err(e) = &opened {
                    self.error = Some(e.clone());
                }
                let db = self.conn.insert(opened?);
                // The service's writing, a moment: it's asked again at the next look, not waited for on the daemon's loop.
                let _ = db.busy_timeout(std::time::Duration::from_millis(50));
                db
            }
        };
        // A toast that's gone by the time it's asked for isn't the connection's fault.
        f(db).map_err(|e| {
            if !matches!(e, rusqlite::Error::QueryReturnedNoRows) {
                self.conn = None;
                self.error = Some(e.to_string());
            }
            e.to_string()
        })
    }

    /// The notification center's `Mark`, read straight from the database: a read of a file, which costs Windows nothing. Asking
    /// the listener has WpnUserService gather every notification there is, each time: tens of ms of its time with a few hundred of them,
    /// and with some setups, a stream of writes to its database. None if the database can't be read.
    fn mark(&mut self) -> Option<Mark> {
        self.ask(|db| {
            db.prepare_cached("select coalesce(max(Id), 0), count(*), coalesce(max([Order]), 0) from Notification where Type = 'toast'")?
                .query_row([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        })
        .ok()
    }

    /// Every toast in the notification center that hasn't expired, oldest first: its id, and the app it's from (its AUMID).
    fn toasts(&mut self) -> Result<Vec<(u32, String)>, String> {
        let now = filetime_now();
        self.ask(|db| {
            let mut q = db.prepare_cached(
                "select n.Id, h.PrimaryId from Notification n join NotificationHandler h on h.RecordId = n.HandlerId \
                 where n.Type = 'toast' and (n.ExpiryTime is null or n.ExpiryTime = 0 or n.ExpiryTime > ?1) order by n.Id",
            )?;
            q.query_map([now], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?)))?.collect()
        })
    }

    /// The toast's XML as the app sent it, and its data-binding values (progress bars bind theirs).
    fn payload(&mut self, id: u32) -> Result<(String, HashMap<String, String>), String> {
        self.ask(|db| {
            let bytes: Vec<u8> = db.prepare_cached("select Payload from Notification where Id = ?1")?.query_row([id], |r| r.get(0))?;
            let mut data = HashMap::new();
            if let Ok(mut q) = db.prepare_cached("select Key, Value from NotificationData where NotificationId = ?1")
                && let Ok(rows) = q.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                    data.extend(rows.flatten());
                }
            Ok((String::from_utf8_lossy(&bytes).into_owned(), data))
        })
    }
}

/// Whether Windows lets PimpMyShell read notifications (Settings > Privacy & security > Notifications). Unknown
/// counts as yes: it's what Listener::new asks for.
pub fn access_allowed() -> bool {
    UserNotificationListener::Current()
        .and_then(|l| l.GetAccessStatus())
        .map_or(true, |a| matches!(a, UserNotificationListenerAccessStatus::Allowed | UserNotificationListenerAccessStatus::Unspecified))
}

/// What's said when Windows doesn't let notifications be read.
const DENIED: &str = "notification access denied (Settings > Privacy & security > Notifications)";

/// The package of the packaged app `aumid` is (`<family>!<app>`): what its ms-appx addresses and its activator go by. None
/// for an app that isn't packaged, or one that isn't installed for this user any more.
fn package_of(aumid: &str) -> Option<Package> {
    let (family, _) = aumid.split_once('!')?;
    let found = windows::Management::Deployment::PackageManager::new().ok()?.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(family)).ok()?;
    let installed = found.into_iter().find_map(|p| p.InstalledPath().ok())?;
    Some(Package { family: family.to_string(), installed: PathBuf::from(installed.to_string()) })
}

/// The listener, on a thread of its own: what it asks goes to a service of Windows', and one that doesn't answer (it's hung, or it's
/// asking you whether notifications may be read) keeps whoever asked for as long as it likes. The main loop asks, and looks back for the
/// answer: it never waits for one.
pub struct Listening {
    asks: Sender<Ask>,
    heard: Receiver<Heard>,
    bell: Arc<Bell>,
    /// When the thread was asked for what it hasn't answered yet (`awake`, seconds). It's asked for one thing at a time.
    asked: Option<u64>,
    /// Windows lets notifications be read, and answers.
    up: bool,
    held: usize,
    holds: HashSet<u32>,
}

enum Ask {
    Look,
    Remove(u32),
}

/// What comes back.
pub enum Heard {
    /// It's listening now: Windows lets it. Or again, after `Late`.
    Up,
    /// It can't, as it starts (it's over then), or it couldn't just now: why, and whether Windows still lets it.
    Failed { why: String, allowed: bool },
    New(Vec<Incoming>),
    /// It hasn't answered for `LATE`: nothing's asked of it till it has.
    Late,
    /// What was in the center at a look: how many (`Listener::held`), and which, where that changed.
    Center(usize, Option<HashSet<u32>>),
}

/// How long an answer may take, in seconds, before the banners go back to Windows, which shows them meanwhile.
const LATE: u64 = 20;

/// What wakes the main loop for something heard.
struct Bell(HANDLE);

unsafe impl Send for Bell {}
unsafe impl Sync for Bell {}

impl Drop for Bell {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Listening {
    pub fn start(from_database: bool) -> Result<Listening, String> {
        Listening::with(move || {
            // Shell item APIs (icons) need COM on this thread.
            let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
            Listener::new(from_database)
        })
    }

    fn with<E: Ear>(open: impl FnOnce() -> Result<E, String> + Send + 'static) -> Result<Listening, String> {
        let bell = Arc::new(Bell(unsafe { CreateEventW(None, false, false, None) }.map_err(e)?));
        let ((asks, asked), (tell, heard)) = (channel(), channel());
        let ring = bell.clone();
        let hear = move || {
            let say = |what, wakes: bool| {
                let there = tell.send(what).is_ok();
                if wakes {
                    let _ = unsafe { SetEvent(ring.0) };
                }
                there
            };
            let mut ear = match open() {
                Ok(ear) => ear,
                Err(why) => {
                    say(Heard::Failed { why, allowed: E::allowed() }, true);
                    return;
                }
            };
            let mut looks = None;
            say(Heard::Up, true);
            while let Ok(ask) = asked.recv() {
                let found = match ask {
                    Ask::Remove(id) => {
                        ear.remove(id);
                        continue;
                    }
                    Ask::Look => ear.look(),
                };
                let which = (looks != Some(ear.looks())).then(|| ear.holds());
                looks = Some(ear.looks());
                // The loop isn't woken for a look that found nothing: it sees that at its next turn.
                let wakes = which.is_some();
                let there = match found {
                    Ok(new) => say(Heard::Center(ear.held(), which), false) && say(Heard::New(new), wakes),
                    Err(why) => say(Heard::Failed { why, allowed: E::allowed() }, true),
                };
                if !there {
                    break;
                }
            }
        };
        std::thread::Builder::new().name("notifications".into()).spawn(hear).map_err(|e| e.to_string())?;
        Ok(Listening { asks, heard, bell, asked: Some(crate::supervisor::awake().as_secs()), up: false, held: 0, holds: HashSet::new() })
    }

    /// Asks for what's new, if it's listening and isn't at that already.
    pub fn ask(&mut self) {
        if self.up && self.asked.is_none() && self.asks.send(Ask::Look).is_ok() {
            self.asked = Some(crate::supervisor::awake().as_secs());
        }
    }

    /// The next thing it's heard, if there's one.
    pub fn next(&mut self) -> Option<Heard> {
        self.next_at(crate::supervisor::awake().as_secs())
    }

    fn next_at(&mut self, now: u64) -> Option<Heard> {
        loop {
            match self.heard.try_recv() {
                Ok(Heard::Center(held, which)) => {
                    self.held = held;
                    if let Some(which) = which {
                        self.holds = which;
                    }
                }
                Ok(Heard::Up) => {
                    (self.up, self.asked) = (true, None);
                    return Some(Heard::Up);
                }
                // An answer at last, after `Late`. What it found isn't shown: Windows' own banners have come back meanwhile, and there's no
                // telling which of it they've shown already.
                Ok(Heard::New(_)) if !self.up => {
                    (self.up, self.asked) = (true, None);
                    return Some(Heard::Up);
                }
                Ok(said) => {
                    self.asked = None;
                    return Some(said);
                }
                // Said once: it isn't listening from here on.
                Err(TryRecvError::Disconnected) if self.up || self.asked.is_some() => {
                    (self.up, self.asked) = (false, None);
                    return Some(Heard::Failed { why: "the notifications' thread ended".into(), allowed: true });
                }
                Err(_) if self.up && self.asked.is_some_and(|at| now.saturating_sub(at) >= LATE) => {
                    self.up = false;
                    return Some(Heard::Late);
                }
                Err(_) => return None,
            }
        }
    }

    /// Whether it's listening: Windows lets it, and answers.
    pub fn is_up(&self) -> bool {
        self.up
    }

    /// Set when there's something to hear.
    pub fn event(&self) -> HANDLE {
        self.bell.0
    }

    /// `Listener::held`, as of the last look.
    pub fn held(&self) -> usize {
        self.held
    }

    /// Whether notification `id` was still there at the last look (an app takes back a call that ended).
    pub fn holds(&self, id: u32) -> bool {
        self.holds.contains(&id)
    }

    /// Take it out of the notification center, as Windows does after an activation.
    pub fn remove(&self, id: u32) {
        let _ = self.asks.send(Ask::Remove(id));
    }
}

/// What the thread listens with: Windows' listener, or a test's.
trait Ear {
    fn look(&mut self) -> Result<Vec<Incoming>, String>;
    fn held(&self) -> usize;
    fn holds(&self) -> HashSet<u32>;
    /// How many times what's in the center was really looked at.
    fn looks(&self) -> u64;
    fn remove(&self, id: u32);
    fn allowed() -> bool;
}

impl Ear for Listener {
    fn look(&mut self) -> Result<Vec<Incoming>, String> {
        self.poll()
    }

    fn held(&self) -> usize {
        Listener::held(self)
    }

    fn holds(&self) -> HashSet<u32> {
        self.seen.clone()
    }

    fn looks(&self) -> u64 {
        self.looks
    }

    fn remove(&self, id: u32) {
        if let Err(err) = self.inner.RemoveNotification(id) {
            crate::log(format!("couldn't remove notification {id}: {err}"));
        }
    }

    fn allowed() -> bool {
        access_allowed()
    }
}

impl Listener {
    /// `from_database`: what's arrived is found in the notification platform's database alone, and the listener's only
    /// asked whether notifications may be read (the privacy setting is Windows' to keep, whoever does the reading).
    pub fn new(from_database: bool) -> Result<Listener, String> {
        let inner = UserNotificationListener::Current().map_err(e)?;
        let mut access = inner.GetAccessStatus().map_err(e)?;
        // Asked for once a run: asking again while it's undecided only puts Windows' question up again.
        static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if access == UserNotificationListenerAccessStatus::Unspecified && !ASKED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            access = inner.RequestAccessAsync().and_then(|op| op.join()).map_err(e)?;
        }
        if access != UserNotificationListenerAccessStatus::Allowed {
            return Err(DENIED.into());
        }
        let now = std::time::Instant::now();
        let mut l = Listener {
            inner,
            seen: HashSet::new(),
            apps: HashMap::new(),
            mark: None,
            asked: None,
            db: Db::new(),
            from_database,
            packages: HashMap::new(),
            failures: 0,
            wait_until: None,
            allowed_at: Some(now),
            said_unreadable: false,
            looks: 0,
        };
        // Whatever is already in the notification center is old news.
        l.mark = l.db.mark();
        l.seen = match l.db.toasts() {
            Ok(rows) if from_database => rows.into_iter().map(|(id, _)| id).collect(),
            _ => l.current()?.iter().filter_map(|n| n.Id().ok()).collect(),
        };
        l.asked = Some(now);
        Ok(l)
    }

    /// Whether Windows still lets notifications be read: it's said to fail silently once it doesn't, with an empty list,
    /// so it's asked. With the listener, at every ask of it; with the database, now and then.
    fn allowed(&mut self, now: std::time::Instant) -> Result<(), String> {
        if self.from_database && self.allowed_at.is_some_and(|at| now.duration_since(at) < RECHECK) {
            return Ok(());
        }
        self.allowed_at = Some(now);
        match self.inner.GetAccessStatus().map_err(e)? {
            UserNotificationListenerAccessStatus::Allowed => Ok(()),
            _ => Err(DENIED.into()),
        }
    }

    fn current(&self) -> Result<Vec<UserNotification>, String> {
        let list = self.inner.GetNotificationsAsync(NotificationKinds::Toast).and_then(|op| op.join()).map_err(e)?;
        Ok(list.into_iter().collect())
    }

    /// Notifications that arrived since the last poll, oldest first. The listener is only asked when the database says something
    /// came or went (read first, so that what comes meanwhile is seen next time), or now and then in case; or every time, if the
    /// database can't be read.
    ///
    /// An ask that fails isn't made again at the next look: after each failure in a row nothing's asked for twice as long
    /// (`backoff`), and the failure's only said the first time and now and then. And with the database unreadable, Windows
    /// is asked every few seconds, not at every look.
    pub fn poll(&mut self) -> Result<Vec<Incoming>, String> {
        let now = std::time::Instant::now();
        if self.wait_until.is_some_and(|until| now < until) {
            return Ok(Vec::new());
        }
        let mark = self.db.mark();
        match (&mark, self.db.error.take()) {
            (None, Some(why)) if !self.said_unreadable => {
                crate::log(format!("the notification database can't be read ({why}): Windows is asked every {} s instead", UNREADABLE_EVERY.as_secs()));
                self.said_unreadable = true;
            }
            (Some(_), _) if self.said_unreadable => {
                crate::log("the notification database can be read again");
                self.said_unreadable = false;
            }
            _ => {}
        }
        let since = self.asked.map(|at| now.duration_since(at));
        let due = match &mark {
            Some(_) => mark != self.mark || since.is_none_or(|s| s >= RECHECK),
            None => since.is_none_or(|s| s >= UNREADABLE_EVERY),
        };
        if !due {
            return Ok(Vec::new());
        }
        self.asked = Some(now);
        let found = self.allowed(now).and_then(|()| if self.from_database && mark.is_some() { self.by_rows() } else { self.by_listener() });
        match found {
            Ok(out) => {
                (self.mark, self.failures, self.wait_until) = (mark, 0, None);
                ARRIVED.fetch_add(out.len() as u64, std::sync::atomic::Ordering::Relaxed);
                Ok(out)
            }
            Err(why) => {
                self.failures += 1;
                self.wait_until = Some(now + backoff(self.failures));
                // The service behind it may have been restarted (leaks.rs, for one, does that), and what was got from the one
                // before is no good then.
                if let Ok(fresh) = UserNotificationListener::Current() {
                    self.inner = fresh;
                }
                if self.failures == 1 || self.failures.is_multiple_of(20) { Err(why) } else { Ok(Vec::new()) }
            }
        }
    }

    /// What's new in the notification center, by Windows' listener: it gathers every notification there is, each time.
    fn by_listener(&mut self) -> Result<Vec<Incoming>, String> {
        let mut now = self.current()?;
        // Each id asked for once: with a thousand notifications, asking for each one's over and over as they're compared adds up.
        now.sort_by_cached_key(|n| n.Id().unwrap_or(0));
        let mut out = Vec::new();
        let mut ids = HashSet::new();
        for n in now {
            let Ok(id) = n.Id() else { continue };
            ids.insert(id);
            if !self.seen.contains(&id) {
                out.extend(self.describe(&n, id));
            }
        }
        self.seen = ids;
        self.looks += 1;
        Ok(out)
    }

    /// What's new in the notification center, by the database alone: nothing's asked of Windows' notification service.
    fn by_rows(&mut self) -> Result<Vec<Incoming>, String> {
        let rows = self.db.toasts()?;
        let mut out = Vec::new();
        let mut ids = HashSet::new();
        for (id, aumid) in rows {
            ids.insert(id);
            if !self.seen.contains(&id) {
                out.push(self.describe_row(id, aumid));
            }
        }
        self.seen = ids;
        self.looks += 1;
        Ok(out)
    }

    /// A toast as the database has it: its app by the AUMID alone (the listener would give its package and its name).
    fn describe_row(&mut self, id: u32, aumid: String) -> Incoming {
        let package = self.packages.entry(aumid.clone()).or_insert_with(|| package_of(&aumid)).clone();
        let (app, icon) = match self.apps.get(&aumid) {
            Some(known) => known.clone(),
            None => {
                let known = identity(&aumid, None);
                self.apps.insert(aumid.clone(), known.clone());
                known
            }
        };
        let mut t = Incoming {
            id,
            aumid,
            app,
            attribution: String::new(),
            title: String::new(),
            body: String::new(),
            icon,
            logo: None,
            circle: false,
            image: None,
            launch: (String::new(), Activation::App),
            actions: Vec::new(),
            progress: None,
            long: false,
            sticky: false,
            more: 0,
            package,
            ptv: false,
            scene: None,
            sample: None,
        };
        if let Err(err) = self.db.payload(id).and_then(|(xml, data)| t.read_payload(&xml, &data)) {
            crate::log(format!("couldn't read toast {id}'s layout ({err}): showing its app only"));
        }
        if t.title.is_empty() {
            t.title = t.app.clone();
        }
        t
    }

    /// How many notifications the notification center held when it was last looked at: each ask of the listener costs Windows
    /// more the more there are (see `mark`), so the daemon asks less often then.
    pub fn held(&self) -> usize {
        self.mark.map_or(self.seen.len(), |m| usize::try_from(m.1).unwrap_or(0))
    }

    fn describe(&mut self, n: &UserNotification, id: u32) -> Option<Incoming> {
        let info = n.AppInfo().ok()?;
        let aumid = info.AppUserModelId().ok()?.to_string();
        let package = info.Package().ok().and_then(|p| {
            Some(Package { family: p.Id().ok()?.FamilyName().ok()?.to_string(), installed: PathBuf::from(p.InstalledPath().ok()?.to_string()) })
        });
        let (app, icon) = match self.apps.get(&aumid) {
            Some(known) => known.clone(),
            None => {
                let known = identity(&aumid, info.DisplayInfo().ok());
                self.apps.insert(aumid.clone(), known.clone());
                known
            }
        };
        let mut t = Incoming {
            id,
            aumid,
            app,
            attribution: String::new(),
            title: String::new(),
            body: String::new(),
            icon,
            logo: None,
            circle: false,
            image: None,
            launch: (String::new(), Activation::App),
            actions: Vec::new(),
            progress: None,
            long: false,
            sticky: false,
            more: 0,
            package,
            ptv: false,
            scene: None,
            sample: None,
        };
        if let Err(err) = self.db.payload(id).and_then(|(xml, data)| t.read_payload(&xml, &data)) {
            // Text-only fallback straight from the listener.
            crate::log(format!("couldn't read toast {id}'s layout ({err}): showing its text only"));
            let texts: Vec<String> = n
                .Notification()
                .and_then(|t| t.Visual())
                .and_then(|v| v.GetBinding(&KnownNotificationBindings::ToastGeneric()?))
                .and_then(|b| b.GetTextElements())
                .map(|els| els.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string()).collect())
                .unwrap_or_default();
            t.set_texts(texts);
        }
        if t.title.is_empty() {
            t.title = t.app.clone();
        }
        Some(t)
    }
}

/// Whether Windows keeps a toast on screen until it's dismissed, going by the toast schema: alarms and incoming calls,
/// and reminders that have a button (without one, the scenario is ignored). `urgent` is about getting past do not
/// disturb, not about staying.
fn stays(scenario: &str, buttons: usize) -> bool {
    match scenario {
        "alarm" | "incomingCall" => true,
        "reminder" => buttons > 0,
        _ => false,
    }
}

fn attr(el: &XmlElement, name: &str) -> String {
    el.GetAttribute(&HSTRING::from(name)).map(|s| s.to_string()).unwrap_or_default()
}

fn elements(root: &XmlElement, xpath: &str) -> Vec<XmlElement> {
    root.SelectNodes(&HSTRING::from(xpath))
        .map(|l| l.into_iter().filter_map(|n| windows_core::Interface::cast(&n).ok()).collect())
        .unwrap_or_default()
}

/// `%41` -> `A`, and forward slashes to backslashes: a file URI's path as a Windows path.
fn uri_path(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        // The two after it as bytes, not as a slice of the text: one that ends inside a letter (`%2日`) would panic.
        if b[i] == b'%' && i + 2 < b.len()
            && let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).replace('/', "\\")
}

impl Incoming {
    fn set_texts(&mut self, texts: Vec<String>) {
        let mut texts = texts.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        self.title = texts.next().unwrap_or_default();
        self.body = texts.collect::<Vec<_>>().join(" · ");
    }

    fn read_payload(&mut self, xml: &str, data: &HashMap<String, String>) -> Result<(), String> {
        let doc = XmlDocument::new().map_err(e)?;
        doc.LoadXml(&HSTRING::from(xml)).map_err(e)?;
        let toast = doc.DocumentElement().map_err(e)?;
        let launch = attr(&toast, "launch");
        let kind = Activation::parse(&attr(&toast, "activationType"), &launch).unwrap_or(Activation::App);
        self.launch = (launch, kind);
        self.long = attr(&toast, "duration") == "long";
        let buttons = elements(&toast, "actions/action").iter().filter(|a| attr(a, "placement") != "contextmenu").count();
        self.sticky = stays(&attr(&toast, "scenario"), buttons);
        if let Some(h) = elements(&toast, "header").first() {
            self.attribution = attr(h, "title");
        }

        let bindings = elements(&toast, "visual/binding");
        let binding = bindings.iter().find(|b| attr(b, "template") == "ToastGeneric").or(bindings.first()).ok_or("no <binding>")?;
        let legacy = attr(binding, "template") != "ToastGeneric";

        let mut texts = Vec::new();
        for t in elements(binding, ".//text") {
            let s = t.InnerText().map(|s| s.to_string()).unwrap_or_default();
            if attr(&t, "placement") == "attribution" {
                self.attribution = if self.attribution.is_empty() { s } else { format!("{} · {s}", self.attribution) };
            } else {
                texts.push(s);
            }
        }
        self.set_texts(texts);

        // <progress title value valueStringOverride status>, any of them possibly "{bound}".
        if let Some(p) = elements(binding, "progress").first() {
            let get = |name: &str| {
                let v = attr(p, name);
                match v.strip_prefix('{').and_then(|k| k.strip_suffix('}')) {
                    Some(key) => data.get(key).cloned().unwrap_or_default(),
                    None => v,
                }
            };
            let value = get("value");
            self.progress = Some(if value == "indeterminate" { -1.0 } else { value.parse::<f64>().unwrap_or(0.0).clamp(0.0, 1.0) });
            let amount = Some(get("valueStringOverride")).filter(|s| !s.is_empty()).or_else(|| {
                self.progress.filter(|v| *v >= 0.0).map(|v| format!("{:.0}%", v * 100.0))
            });
            let line: Vec<String> = [get("title"), amount.unwrap_or_default(), get("status")].into_iter().filter(|s| !s.is_empty()).collect();
            let line = line.join(" · ");
            self.body = if self.body.is_empty() { line } else { format!("{} · {line}", self.body) };
        }

        for img in elements(binding, ".//image") {
            let Some(path) = self.resolve(&attr(&img, "src")) else { continue };
            match attr(&img, "placement").as_str() {
                "appLogoOverride" => {
                    self.circle = attr(&img, "hint-crop") == "circle";
                    self.logo = Some(path);
                }
                // Legacy templates show their image where the logo goes.
                _ if legacy => self.logo = self.logo.take().or(Some(path)),
                "hero" => self.image = Some(path),
                _ => self.image = self.image.take().or(Some(path)),
            }
        }

        for a in elements(&toast, "actions/action") {
            // Context-menu entries aren't buttons; reply buttons need their (unsupported) text box.
            if attr(&a, "placement") == "contextmenu" || !attr(&a, "hint-inputId").is_empty() {
                continue;
            }
            let args = attr(&a, "arguments");
            let Some(kind) = Activation::parse(&attr(&a, "activationType"), &args) else { continue };
            let mut label = attr(&a, "content");
            if label.is_empty() && kind == Activation::Dismiss {
                label = "Dismiss".into();
            }
            self.actions.push(Action { label, args, kind });
        }
        Ok(())
    }

    /// An image src as a local file: file:///, plain paths, and a packaged app's ms-appx:/// and
    /// ms-appdata:///local/. Remote images are skipped, those on another PC's share with them: only looking for one goes to that PC.
    fn resolve(&self, src: &str) -> Option<PathBuf> {
        let lower = src.to_ascii_lowercase();
        let path = if lower.starts_with("file:///") {
            PathBuf::from(uri_path(&src[8..]))
        } else if lower.starts_with("ms-appx:///") {
            scaled(&self.package.as_ref()?.installed.join(uri_path(&src[11..])))?
        } else if lower.starts_with("ms-appdata:///local/") {
            let packages = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Packages");
            packages.join(&self.package.as_ref()?.family).join("LocalState").join(uri_path(&src[20..]))
        } else if lower.contains("://") {
            return None;
        } else {
            PathBuf::from(src)
        };
        (!elsewhere(&path) && path.is_file()).then_some(path)
    }
}

/// Whether a path is on another PC, or no file's at all: anything but a drive's, or one that names no drive.
fn elsewhere(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    match path.components().next() {
        Some(Component::Prefix(p)) => !matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)),
        _ => false,
    }
}

/// Packaged assets are often stored per scale (`logo.scale-200.png` for `logo.png`); take the
/// exact file or the largest scale.
fn scaled(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    let (stem, ext) = (path.file_stem()?.to_string_lossy().into_owned(), path.extension()?.to_string_lossy().into_owned());
    let (prefix, suffix) = (format!("{stem}.scale-"), format!(".{ext}"));
    let mut best: Option<(u32, PathBuf)> = None;
    for entry in std::fs::read_dir(path.parent()?).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(scale) = name.strip_prefix(&prefix).and_then(|r| r.strip_suffix(&suffix)) else { continue };
        let scale: u32 = scale.parse().unwrap_or(0);
        if best.as_ref().is_none_or(|(s, _)| scale > *s) {
            best = Some((scale, entry.path()));
        }
    }
    best.map(|(_, p)| p)
}

/// `HKCU`, then `HKLM`, `Software\Classes\AppUserModelId\<AUMID>` value: where apps that aren't
/// in a package register their toast name, icon and activator.
fn aumid_value(aumid: &str, name: &str) -> Option<String> {
    let key = HSTRING::from(format!(r"Software\Classes\AppUserModelId\{aumid}"));
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let err = unsafe { RegGetValueW(root, &key, &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size)) };
        if err == ERROR_SUCCESS {
            return Some(String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]));
        }
    }
    None
}

/// Display name and icon, the way Windows picks them for a toast header.
/// What the Start menu calls the app `aumid` is: for one that neither registered a name nor came with one (a toast found in
/// the database, with no listener to say whose it is).
fn start_name(aumid: &str) -> Option<String> {
    use windows::Win32::UI::Shell::{IShellItem, SIGDN_NORMALDISPLAY};
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(format!(r"shell:AppsFolder\{aumid}")), None).ok()?;
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let said = name.to_string().ok();
        CoTaskMemFree(Some(name.0.cast()));
        said
    }
}

/// The name of the app that goes by `aumid`, as people know it.
pub(crate) fn app_name(aumid: &str) -> String {
    let display = windows::ApplicationModel::AppInfo::GetFromAppUserModelId(&HSTRING::from(aumid)).and_then(|i| i.DisplayInfo()).ok();
    let name = name_of(aumid, display.as_ref());
    // One with no name anywhere goes by its program's: "player.exe" is Player.
    match name.strip_suffix(".exe") {
        Some(program) => program.char_indices().map(|(i, c)| if i == 0 { c.to_ascii_uppercase() } else { c }).collect(),
        None => name,
    }
}

fn name_of(aumid: &str, display: Option<&windows::ApplicationModel::AppDisplayInfo>) -> String {
    let registered = aumid_value(aumid, "DisplayName").map(|n| {
        if !n.starts_with('@') {
            return n;
        }
        // "@C:\...\x.dll,-5": a resource string.
        let mut buf = [0u16; 512];
        match unsafe { SHLoadIndirectString(&HSTRING::from(&n), &mut buf, None) } {
            Ok(()) => String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)]),
            Err(_) => n,
        }
    });
    registered
        .filter(|n| !n.is_empty())
        .or_else(|| display.and_then(|d| d.DisplayName().ok()).map(|s| s.to_string()))
        .filter(|n| !n.is_empty())
        .or_else(|| start_name(aumid))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| aumid.to_string())
}

fn identity(aumid: &str, display: Option<windows::ApplicationModel::AppDisplayInfo>) -> (String, Option<PathBuf>) {
    let name = name_of(aumid, display.as_ref());
    let icon = aumid_value(aumid, "IconUri")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| save_logo(display.as_ref(), aumid).inspect_err(|err| crate::log(format!("couldn't get {name}'s icon: {err}"))).ok());
    (name, icon)
}

/// The app's icon as an image file the TAP can load (the TAP reads files, not WinRT streams).
/// The shell's AppsFolder knows every app with a Start entry, packaged or not; the package
/// logo is the fallback.
fn save_logo(display: Option<&windows::ApplicationModel::AppDisplayInfo>, aumid: &str) -> Result<PathBuf, String> {
    let bytes = match shell_icon(aumid) {
        Ok(png) => png,
        Err(shell_err) => {
            let display = display.ok_or(shell_err)?;
            let stream = display.GetLogo(Size { Width: 64.0, Height: 64.0 }).and_then(|r| r.OpenReadAsync()).and_then(|op| op.join()).map_err(e)?;
            let size = stream.Size().map_err(e)? as u32;
            let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).map_err(e)?).map_err(e)?;
            reader.LoadAsync(size).and_then(|op| op.join()).map_err(e)?;
            let mut bytes = vec![0u8; size as usize];
            reader.ReadBytes(&mut bytes).map_err(e)?;
            bytes
        }
    };
    let dir = data_dir().join("icons");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name: String = aumid.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    let path = dir.join(format!("{name}.img"));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

// ---------------------------------------------------------------------------------------------
// Activation

/// The app's `INotificationActivationCallback` CLSID, if it has one.
fn activator(t: &Incoming) -> Option<GUID> {
    let text = aumid_value(&t.aumid, "CustomActivator").or_else(|| {
        // Packaged desktop apps declare it in their manifest instead.
        let manifest = std::fs::read_to_string(t.package.as_ref()?.installed.join("AppxManifest.xml")).ok()?;
        let key = "ToastActivatorCLSID=\"";
        let at = manifest.find(key)? + key.len();
        Some(format!("{{{}}}", manifest[at..].split('"').next()?.trim_matches(['{', '}'])))
    })?;
    unsafe { CLSIDFromString(&HSTRING::from(text)) }.ok()
}

pub(crate) fn open(uri: &str) -> Result<(), String> {
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(uri), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    // Only the scheme, for the log: the rest of a toast's link can say who it's about.
    if r.0 as usize > 32 { Ok(()) } else { Err(format!("ShellExecute({}:) failed ({})", uri.split(':').next().unwrap_or(""), r.0 as usize)) }
}

/// Do what clicking `args` on the real toast would. Returns how it went, for the log.
pub fn activate(t: &Incoming, args: &str, kind: Activation) -> Result<String, String> {
    match kind {
        Activation::Dismiss => Ok("dismissed".into()),
        Activation::Protocol => open(args).map(|()| format!("opened {}'s link", t.app)),
        Activation::App => {
            if let Some(clsid) = activator(t) {
                let cb: INotificationActivationCallback = unsafe { CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER) }.map_err(e)?;
                unsafe { cb.Activate(&HSTRING::from(&t.aumid), &HSTRING::from(args), &[]) }.map_err(e)?;
                return Ok(format!("activated {} via its activator", t.app));
            }
            if t.package.is_some() {
                let mgr: IApplicationActivationManager =
                    unsafe { CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER) }.map_err(e)?;
                unsafe { mgr.ActivateApplication(&HSTRING::from(&t.aumid), &HSTRING::from(args), AO_NONE) }.map_err(e)?;
                return Ok(format!("launched {} with the toast's arguments", t.app));
            }
            // No activator: the app has no way to be told about a click from outside, so it's started, as its Start
            // menu entry would. Only what has no entry falls back on showing the real notification.
            match open(&format!(r"shell:AppsFolder\{}", t.aumid)) {
                Ok(()) => Ok(format!("started {}", t.app)),
                Err(_) => open("ms-actioncenter:").map(|()| format!("{} can't be started; opened the notification center", t.app)),
            }
        }
    }
}

/// What a click would do, for the question before it's done (`activate` is what does it): the question, and each thing
/// it would touch, exactly.
pub struct Plan {
    pub question: String,
    /// The line under the question: what this is about.
    pub about: String,
    pub rows: Vec<(String, String)>,
    /// The program a link opens in, for the one line a card has room for.
    pub opens_in: Option<String>,
}

/// Launch arguments for reading. Apps often pack them as `key`, `value` on lines of their own (Firefox does): those
/// become `key: value`. Anything else is as it came.
fn readable(args: &str) -> String {
    let lines: Vec<&str> = args.lines().collect();
    let keys = lines.iter().step_by(2).all(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    if lines.len() < 2 || !lines.len().is_multiple_of(2) || !keys {
        return args.to_string();
    }
    lines.chunks(2).map(|kv| format!("{}: {}", kv[0], kv[1])).collect::<Vec<_>>().join("\n")
}

impl Plan {
    /// The one line a card has room for: what it opens, and the program by its file name.
    fn line(&self) -> String {
        let first = self.rows.first().map_or("", |(_, v)| v.as_str());
        match &self.opens_in {
            Some(exe) => format!("{first} · {}", exe.rsplit('\\').next().unwrap_or(exe)),
            None => first.to_string(),
        }
    }
}

impl Incoming {
    /// What the card itself asks before each thing that can be clicked on it: `<what's clicked>`, the question and the
    /// line under it, for `toast show`'s `ask=`.
    pub fn asks(&self) -> Vec<String> {
        let targets = std::iter::once(("open".to_string(), self.launch.0.as_str(), self.launch.1))
            .chain(self.actions.iter().enumerate().map(|(i, a)| (format!("action {i}"), a.args.as_str(), a.kind)));
        targets.filter_map(|(what, args, kind)| plan(self, args, kind).map(|p| format!("{what}\u{1f}{}\u{1f}{}", p.question, p.line()))).collect()
    }
}

/// None: it has nothing to ask about (a dismiss).
pub fn plan(t: &Incoming, args: &str, kind: Activation) -> Option<Plan> {
    use crate::lang::toasts as says;
    let row = |label: says::Id, value: String| (label.t().to_string(), value);
    let arguments = || Some(args).filter(|a| !a.is_empty()).map(|a| row(says::ARGUMENTS, readable(a)));
    let open_app = says::OPEN_APP.with(&[("app", &t.app)]);
    let from = says::FROM.with(&[("app", &t.app)]);
    // The question names the app, so what's left to say is which notification this is.
    let about = if t.title.is_empty() || t.title == t.app { from.clone() } else { t.title.clone() };
    match kind {
        Activation::Dismiss => None,
        Activation::Protocol => {
            let opens_in = handler(args);
            let mut rows = vec![row(says::LINK, args.to_string())];
            rows.extend(opens_in.clone().map(|exe| row(says::OPENS_IN, exe)));
            Some(Plan { question: says::OPEN_LINK.t().into(), about: from, rows, opens_in })
        }
        Activation::App => {
            let mut rows = Vec::new();
            if let Some(clsid) = activator(t) {
                rows.extend(server(&clsid).map(|exe| row(says::PROGRAM, exe)));
                rows.push(row(says::ACTIVATOR, format!("{{{clsid:?}}}")));
                rows.extend(arguments());
            } else if let Some(p) = &t.package {
                rows.push(row(says::APP, t.aumid.clone()));
                rows.push(row(says::INSTALLED_IN, p.installed.display().to_string()));
                rows.extend(arguments());
            } else {
                rows.push(row(says::PROGRAM, target(&t.aumid).unwrap_or_else(|| format!(r"shell:AppsFolder\{}", t.aumid))));
            }
            Some(Plan { question: open_app, about, rows, opens_in: None })
        }
    }
}

/// The program a link's scheme opens with.
fn handler(uri: &str) -> Option<String> {
    let scheme = HSTRING::from(uri.split(':').next()?);
    let mut size = 1024u32;
    let mut path = vec![0u16; size as usize];
    unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, &scheme, None, Some(windows_core::PWSTR(path.as_mut_ptr())), &mut size) }.ok().ok()?;
    Some(String::from_utf16_lossy(&path[..(size as usize).saturating_sub(1)]))
}

/// The file behind a COM class, as the registry has it: an exe, or a DLL hosted in a surrogate process, as Firefox's is.
fn server(clsid: &GUID) -> Option<String> {
    ["LocalServer32", "InProcServer32"].iter().find_map(|kind| {
        let key = format!(r"CLSID\{{{clsid:?}}}\{kind}");
        let mut text = [0u16; 1024];
        let mut size = size_of_val(&text) as u32;
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
        unsafe { RegGetValueW(HKEY_CLASSES_ROOT, &HSTRING::from(key), PCWSTR::null(), flags, None, Some(text.as_mut_ptr().cast()), Some(&mut size)) }.ok().ok()?;
        Some(String::from_utf16_lossy(&text[..text.iter().position(|&c| c == 0)?]).trim_matches('"').to_string())
    })
}

/// What a Start menu entry points to.
fn target(aumid: &str) -> Option<String> {
    // PKEY_Link_TargetParsingPath.
    let key = PROPERTYKEY { fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25), pid: 2 };
    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(&HSTRING::from(format!(r"shell:AppsFolder\{aumid}")), None) }.ok()?;
    let path = unsafe { item.GetString(&key) }.ok()?;
    let text = unsafe { path.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(path.0 as _)) };
    text
}

/// `shell:AppsFolder\<AUMID>` rendered at 64px (crisp at 32 DIPs on high-DPI), as PNG.
fn shell_icon(aumid: &str) -> Result<Vec<u8>, String> {
    const PX: i32 = 64;
    let name = HSTRING::from(format!(r"shell:AppsFolder\{aumid}"));
    let factory: IShellItemImageFactory = unsafe { SHCreateItemFromParsingName(&name, None) }.map_err(e)?;
    let bitmap = unsafe { factory.GetImage(SIZE { cx: PX, cy: PX }, SIIGBF_ICONONLY) }.map_err(e)?;
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: PX,
            biHeight: -PX, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut px = vec![0u8; (PX * PX * 4) as usize];
    let rows = unsafe {
        let dc = GetDC(None);
        let rows = GetDIBits(dc, bitmap, 0, PX as u32, Some(px.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bitmap.into());
        rows
    };
    if rows != PX {
        return Err("GetDIBits failed".into());
    }
    // Premultiplied BGRA -> straight RGBA.
    for p in px.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        let un = |c: u8| (c as u32 * 255 + a / 2).checked_div(a).map_or(0, |v| v.min(255) as u8);
        let (b, g, r) = (un(p[0]), un(p[1]), un(p[2]));
        p[0] = r;
        p[1] = g;
        p[2] = b;
    }
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, PX as u32, PX as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(&px)).map_err(|e| e.to_string())?;
    Ok(out)
}

/// False while Windows itself holds notifications back (do not disturb, full-screen app,
/// presentation mode, ...).
pub fn windows_accepts_toasts() -> bool {
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_ACCEPTS_NOTIFICATIONS)
}

// ---------------------------------------------------------------------------------------------
// Native banner suppression

fn state_file() -> PathBuf {
    data_dir().join("banners.txt")
}

fn subkey(aumid: &str) -> HSTRING {
    HSTRING::from(format!(r"{SETTINGS}\{aumid}"))
}

fn show_banner(aumid: &str) -> Option<u32> {
    let mut v = 0u32;
    let mut size = 4u32;
    let err = unsafe { RegGetValueW(HKEY_CURRENT_USER, &subkey(aumid), w!("ShowBanner"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut size)) };
    (err == ERROR_SUCCESS).then_some(v)
}

/// Whether the app's `Notifications\Settings` key exists (Windows creates it at the app's first notification).
fn has_key(aumid: &str) -> bool {
    let mut key = HKEY::default();
    let ok = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &subkey(aumid), None, KEY_READ, &mut key) } == ERROR_SUCCESS;
    if ok {
        unsafe {
            let _ = RegCloseKey(key);
        }
    }
    ok
}

/// What an app's `ShowBanner` was before we set it to 0.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Orig {
    /// The key existed without the value.
    Unset,
    Value(u32),
    /// There was no key at all: the app had never notified. We created it.
    NoKey,
}

impl Orig {
    /// `banners.txt` column: "-", "+" or the number. (0.1.0 reads "+" as "-": it deletes the value, keeps the key.)
    fn text(self) -> String {
        match self {
            Orig::Unset => "-".into(),
            Orig::NoKey => "+".into(),
            Orig::Value(v) => v.to_string(),
        }
    }

    fn parse(s: &str) -> Orig {
        match s {
            "+" => Orig::NoKey,
            _ => s.parse().map_or(Orig::Unset, Orig::Value),
        }
    }
}

/// An id that names one app's own settings key: Windows' app ids are short, without spaces or
/// backslashes (a backslash would make it a nested key, and an empty one the Settings key itself).
/// Start menu entries that aren't apps (paths of files and documents, links) don't qualify.
fn is_app_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && !id.contains(['\\', '/', ' ', '\t']) && !id.contains("://") && !id.starts_with('{')
}

/// Apps whose banners we turned off, with what each one's `ShowBanner` was before.
pub struct Banners {
    managed: Vec<(String, Orig)>,
}

impl Banners {
    /// Picks up what a previous run (possibly crashed) left suppressed.
    pub fn load() -> Banners {
        let text = std::fs::read_to_string(state_file()).unwrap_or_default();
        Banners::parse(&text)
    }

    fn parse(text: &str) -> Banners {
        let managed = text.lines().filter_map(|l| l.split_once('\t')).map(|(aumid, orig)| (aumid.to_string(), Orig::parse(orig))).collect();
        Banners { managed }
    }

    fn text(&self) -> String {
        self.managed.iter().map(|(a, o)| format!("{a}\t{}\n", o.text())).collect()
    }

    /// Writes the list down whole (or, empty, takes the file away): whether it's written. A list half written would lose the apps
    /// whose banners are off, for good.
    fn save(&self) -> bool {
        let done = if self.managed.is_empty() {
            std::fs::remove_file(state_file()).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }).map_err(|e| format!("{}: {e}", state_file().display()))
        } else {
            crate::config::write_whole(&state_file(), self.text())
        };
        if let Err(e) = &done {
            crate::log(format!("couldn't save the list of banners we turned off: {e}"));
        }
        done.is_ok()
    }

    pub fn is_managed(&self, aumid: &str) -> bool {
        self.managed.iter().any(|(a, _)| a == aumid)
    }

    /// The user turned this app's banners off themselves: no toast in the taskbar either.
    pub fn user_silenced(&self, aumid: &str) -> bool {
        !self.is_managed(aumid) && show_banner(aumid) == Some(0)
    }

    /// Turn this app's native banner off (no-op if we already did, or the user did).
    pub fn suppress(&mut self, aumid: &str) {
        self.suppress_all([aumid]);
    }

    /// Turn these apps' native banners off: each one written down in `banners.txt` (one write for all of
    /// them) before its setting changes.
    pub fn suppress_all<'a>(&mut self, aumids: impl IntoIterator<Item = &'a str>) {
        let mut new = Vec::new();
        for aumid in aumids {
            if aumid.is_empty() || self.is_managed(aumid) || new.iter().any(|(a, _)| a == aumid) {
                continue;
            }
            let orig = match show_banner(aumid) {
                Some(0) => continue, // the user's own choice
                Some(v) => Orig::Value(v),
                None if has_key(aumid) => Orig::Unset,
                None => Orig::NoKey,
            };
            new.push((aumid.to_string(), orig));
        }
        if new.is_empty() {
            return;
        }
        self.managed.extend(new.iter().cloned());
        // Never off unrecorded: what isn't written down here would never be put back, after a crash.
        if !self.save() {
            self.managed.truncate(self.managed.len() - new.len());
            return;
        }
        let zero = 0u32.to_le_bytes();
        for (aumid, _) in &new {
            let err = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &subkey(aumid), w!("ShowBanner"), REG_DWORD.0, Some(zero.as_ptr() as _), 4) };
            if err != ERROR_SUCCESS {
                crate::log(format!("couldn't turn off banners for {aumid}: {}", err.to_hresult().message()));
            }
        }
    }

    /// Every app that has notified before, i.e. has a settings key with notification history.
    pub fn suppress_known(&mut self, keep: impl Fn(&str) -> bool) {
        let mut apps = Vec::new();
        let mut root = HKEY::default();
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(SETTINGS), None, KEY_READ, &mut root) } == ERROR_SUCCESS {
            collect_apps(root, "", &mut apps);
            unsafe {
                let _ = RegCloseKey(root);
            }
        }
        self.suppress_all(apps.iter().map(String::as_str).filter(|a| !keep(a)));
    }

    /// Apps that may notify but never have (`notifiers`): their banners off ahead of their first toast,
    /// which would otherwise pop natively.
    pub fn suppress_ahead(&mut self, notifiers: &[String], keep: impl Fn(&str) -> bool) {
        let before = self.managed.len();
        self.suppress_all(notifiers.iter().map(String::as_str).filter(|a| is_app_id(a) && !keep(a)));
        let added = self.managed.len() - before;
        if added > 0 {
            crate::log(format!("{added} more app(s) send toasts to the taskbar from their first one"));
        }
    }

    /// Put every banner setting we touched back the way we found it. One that can't be stays on the list, and in `banners.txt`,
    /// for the next restore (or the next run's) to try again: dropped, that app's banners would stay off for good.
    pub fn restore(&mut self) {
        self.put_back_with(put_back);
        self.save();
    }

    /// Each on the list put back by `put_back`, which says whether it was: those that weren't stay.
    fn put_back_with(&mut self, mut put_back: impl FnMut(&str, Orig) -> bool) {
        self.managed.retain(|(aumid, orig)| !aumid.is_empty() && !put_back(aumid, *orig));
    }
}

/// Puts one app's `ShowBanner` back as it was (`orig`): whether it is now.
fn put_back(aumid: &str, orig: Orig) -> bool {
    let err = match orig {
        Orig::Unset => unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &subkey(aumid), w!("ShowBanner")) },
        Orig::NoKey => {
            let err = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &subkey(aumid), w!("ShowBanner")) };
            remove_if_empty(aumid);
            err
        }
        Orig::Value(v) => {
            let b = v.to_le_bytes();
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &subkey(aumid), w!("ShowBanner"), REG_DWORD.0, Some(b.as_ptr() as _), 4) }
        }
    };
    if err != ERROR_SUCCESS && err != windows::Win32::Foundation::ERROR_FILE_NOT_FOUND {
        crate::log(format!("couldn't turn banners back on for {aumid}: {}", err.to_hresult().message()));
        return false;
    }
    true
}

/// A settings key we created ahead of an app's first notification goes again - but only while it's
/// exactly as we left it: no values, no subkeys. Once the app has notified, Windows has filled it in
/// and it stays, as it would have without us.
fn remove_if_empty(aumid: &str) {
    if !is_app_id(aumid) {
        return;
    }
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &subkey(aumid), None, KEY_READ, &mut key) } != ERROR_SUCCESS {
        return;
    }
    let (mut subkeys, mut values) = (0u32, 0u32);
    let err = unsafe { RegQueryInfoKeyW(key, None, None, None, Some(&mut subkeys), None, None, Some(&mut values), None, None, None, None) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if err == ERROR_SUCCESS && subkeys == 0 && values == 0 {
        // RegDeleteKey removes this one key and refuses a key with subkeys.
        let err = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, &subkey(aumid)) };
        if err != ERROR_SUCCESS {
            crate::log(format!("couldn't remove {aumid}'s empty settings key: {}", err.to_hresult().message()));
        }
    }
}

/// Every app that could send a toast: the Start menu's apps (packaged apps, and shortcuts that carry an app
/// id - Telegram, Discord, Chrome) and the ids registered for toasts under `Classes\AppUserModelId` (Firefox's
/// `FirefoxToast-…`, Windows' own senders). Takes a moment (~0.2 s): call it off the main loop.
pub fn notifiers() -> Vec<String> {
    use windows::Win32::UI::Shell::{BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT, SHGetKnownFolderItem, SIGDN_PARENTRELATIVEPARSING};
    let mut out = Vec::new();
    let mut start = || -> windows_core::Result<()> {
        let folder: IShellItem = unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) }?;
        let items: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }?;
        loop {
            let mut got = [None];
            if unsafe { items.Next(&mut got, None) }.is_err() {
                break;
            }
            let Some(item) = got[0].take() else { break };
            if let Ok(id) = unsafe { item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) } {
                out.push(unsafe { id.to_string() }.unwrap_or_default());
                unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(id.0 as _)) };
            }
        }
        Ok(())
    };
    if let Err(err) = start() {
        crate::log(format!("couldn't list the Start menu's apps: {err}"));
    }
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut key = HKEY::default();
        if unsafe { RegOpenKeyExW(root, w!(r"Software\Classes\AppUserModelId"), None, KEY_READ, &mut key) } != ERROR_SUCCESS {
            continue;
        }
        let mut buf = [0u16; 512];
        for i in 0.. {
            let mut len = buf.len() as u32;
            if unsafe { RegEnumKeyExW(key, i, Some(windows_core::PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) } != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        unsafe {
            let _ = RegCloseKey(key);
        }
    }
    out.retain(|id| is_app_id(id));
    out.sort();
    out.dedup();
    out
}

/// AUMIDs may contain backslashes, so app keys nest; an app key is one with a notification history.
fn collect_apps(key: HKEY, prefix: &str, out: &mut Vec<String>) {
    let mut buf = [0u16; 512];
    for i in 0.. {
        let mut len = buf.len() as u32;
        if unsafe { RegEnumKeyExW(key, i, Some(windows_core::PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) } != ERROR_SUCCESS {
            break;
        }
        let name = String::from_utf16_lossy(&buf[..len as usize]);
        let path = if prefix.is_empty() { name.clone() } else { format!(r"{prefix}\{name}") };
        let mut sub = HKEY::default();
        if unsafe { RegOpenKeyExW(key, &HSTRING::from(&name), None, KEY_READ, &mut sub) } != ERROR_SUCCESS {
            continue;
        }
        let has_history = unsafe { RegGetValueW(sub, None, w!("LastNotificationAddedTime"), RRF_RT_ANY, None, None, None) } == ERROR_SUCCESS;
        if has_history {
            out.push(path.clone());
        }
        collect_apps(sub, &path, out);
        unsafe {
            let _ = RegCloseKey(sub);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Ear, Heard, Incoming, LATE, Listening};
    use std::collections::HashSet;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::{Duration, Instant};

    /// Answers a look only when it's let: a service that's hung, for as long as the test likes.
    struct Slow(Receiver<Result<(), String>>, u64);

    impl Ear for Slow {
        fn look(&mut self) -> Result<Vec<Incoming>, String> {
            self.0.recv().map_err(|_| "gone".to_string())??;
            self.1 += 1;
            Ok(Vec::new())
        }
        fn held(&self) -> usize {
            3
        }
        fn holds(&self) -> HashSet<u32> {
            HashSet::from([7])
        }
        fn looks(&self) -> u64 {
            self.1
        }
        fn remove(&self, _: u32) {}
        fn allowed() -> bool {
            true
        }
    }

    fn heard(l: &mut Listening, now: u64) -> Heard {
        let began = Instant::now();
        loop {
            match l.next_at(now) {
                Some(heard) => return heard,
                None if began.elapsed() > Duration::from_secs(10) => panic!("nothing heard"),
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }

    #[test]
    fn a_notification_service_that_doesnt_answer_holds_nobody_up() {
        let (answer, answers) = channel();
        let mut l = Listening::with(move || Ok(Slow(answers, 0))).unwrap();
        assert!(!l.is_up());
        assert!(matches!(heard(&mut l, 0), Heard::Up) && l.is_up());
        // One that answers.
        answer.send(Ok(())).unwrap();
        l.ask();
        assert!(matches!(heard(&mut l, 0), Heard::New(new) if new.is_empty()));
        assert!(l.held() == 3 && l.holds(7) && !l.holds(8));
        // One that doesn't: nothing's waited for, and it's asked for nothing more; then it's said, once.
        let began = Instant::now();
        l.ask();
        l.ask();
        let asked = l.asked.unwrap();
        assert!(l.next_at(asked + LATE - 1).is_none() && l.is_up());
        assert!(matches!(l.next_at(asked + LATE), Some(Heard::Late)) && !l.is_up());
        l.ask();
        assert!(l.next_at(asked + LATE * 9).is_none());
        assert!(began.elapsed() < Duration::from_secs(5));
        // It answers after all: it's listening again, and what it found isn't shown a second time.
        answer.send(Ok(())).unwrap();
        assert!(matches!(heard(&mut l, asked + LATE * 9), Heard::Up) && l.is_up());
        // And a failure is one, whether it was late or not.
        answer.send(Err("no".into())).unwrap();
        l.ask();
        assert!(matches!(heard(&mut l, 0), Heard::Failed { why, allowed: true } if why == "no") && l.is_up());
    }

    /// One whose thread ends in the middle of a look.
    struct Broken;

    impl Ear for Broken {
        fn look(&mut self) -> Result<Vec<Incoming>, String> {
            panic!("as the test has it")
        }
        fn held(&self) -> usize {
            0
        }
        fn holds(&self) -> HashSet<u32> {
            HashSet::new()
        }
        fn looks(&self) -> u64 {
            0
        }
        fn remove(&self, _: u32) {}
        fn allowed() -> bool {
            true
        }
    }

    #[test]
    fn a_listener_whose_thread_has_ended_isnt_listening() {
        let mut l = Listening::with(|| Ok(Broken)).unwrap();
        assert!(matches!(heard(&mut l, 0), Heard::Up) && l.is_up());
        l.ask();
        assert!(matches!(heard(&mut l, 0), Heard::Failed { allowed: true, .. }) && !l.is_up());
        assert!(l.next_at(LATE * 9).is_none(), "it's said once");
    }

    #[test]
    fn a_listener_that_cant_start_says_why() {
        let mut l = Listening::with(|| Err::<Slow, _>("denied".to_string())).unwrap();
        assert!(matches!(heard(&mut l, 0), Heard::Failed { why, .. } if why == "denied") && !l.is_up());
    }

    #[test]
    fn a_picture_on_another_pc_is_never_looked_for() {
        let there = |p: &str| super::elsewhere(std::path::Path::new(p));
        for p in [r"\\server\share\logo.png", "//server/share/logo.png", r"\\?\UNC\server\share\logo.png", r"\\.\pipe\logo"] {
            assert!(there(p), "{p}");
        }
        for p in [r"C:\Users\U\logo.png", r"\\?\C:\logo.png", "C:/logo.png", r"\logo.png", "logo.png"] {
            assert!(!there(p), "{p}");
        }
    }

    /// What a sample card tells the TAP: its own style whatever the settings', the rings only where they aren't the TAP's own,
    /// PTV's name on PTV's, and an id of its kind's own.
    #[test]
    fn a_sample_card_is_shown_as_its_kind() {
        use super::{Incoming, Sample};
        let said = |kind: Sample, rings: u8| Incoming::sample(kind, None).command(5000, kind.style(), rings, None, &[]);
        let plain = said(Sample::Standard, 2);
        assert!(plain.starts_with(&format!("toast show id={} ms=5000 app=PimpMyShell ", Sample::Standard.id())), "{plain}");
        assert!(!plain.contains("style=") && !plain.contains("rings="), "{plain}");
        let gold = said(Sample::Pimped, 2);
        assert!(gold.contains(" style=pimped") && gold.contains(" rings=2") && gold.contains("app=PimpMyShell"), "{gold}");
        assert!(!said(Sample::Pimped, 1).contains("rings="));
        assert!(said(Sample::Pimped, 0).contains(" rings=0"));
        for (kind, style) in [(Sample::Went, " style=ptv-fill"), (Sample::Flushed, " style=ptv-drain")] {
            let space = said(kind, 2);
            assert!(space.contains(style) && space.contains(" app=PTV ") && !space.contains("rings="), "{space}");
            assert!(space.contains(&format!("id={} ", kind.id())), "{space}");
        }
        // Not Windows' long time: the settings' own.
        assert!(Sample::ALL.iter().all(|kind| !Incoming::sample(*kind, None).long));
    }

    #[test]
    fn a_file_uri_reads_as_a_path_whatever_follows_a_percent() {
        use super::uri_path;
        assert_eq!(uri_path("C:/Pictures/a%20b.png"), "C:\\Pictures\\a b.png");
        assert_eq!(uri_path("C:/%E6%97%A5.png"), "C:\\日.png");
        // A percent before a letter that takes more than one byte: it's left as it is, where it once took the daemon down.
        assert_eq!(uri_path("C:/%2日.png"), "C:\\%2日.png");
        assert_eq!(uri_path("C:/%日日"), "C:\\%日日");
        assert_eq!(uri_path("50%"), "50%");
    }

    #[test]
    fn arguments_read_as_pairs_where_they_are_pairs() {
        use super::readable;
        assert_eq!(readable("program\nfirefox\nprofile\nC:\\x"), "program: firefox\nprofile: C:\\x");
        assert_eq!(readable("https://example.com"), "https://example.com");
        assert_eq!(readable("one\ntwo\nthree"), "one\ntwo\nthree");
        assert_eq!(readable("not a key\nvalue"), "not a key\nvalue");
    }

    #[test]
    fn what_stays_until_answered() {
        use super::stays;
        assert!(stays("alarm", 0) && stays("incomingCall", 0));
        // Windows ignores a reminder's scenario unless it has a button.
        assert!(stays("reminder", 1) && !stays("reminder", 0));
        assert!(!stays("urgent", 2) && !stays("", 2));
    }

    use super::*;

    #[test]
    fn app_ids() {
        for ok in ["Telegram.TelegramDesktop", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "FirefoxToast-308046B0AF4A39CB", "Chrome"] {
            assert!(is_app_id(ok), "{ok}");
        }
        for not in [
            "",
            r"{6D809377-6AF0-444B-8957-A3773F02200E}\7-Zip\7zFM.exe",
            r"C:\Program Files\Example\example.exe",
            "https://gitforwindows.org/faq",
            "a b",
            &"x".repeat(129),
        ] {
            assert!(!is_app_id(not), "{not}");
        }
    }

    #[test]
    fn banners_file_round_trips() {
        let text = "A\t-\nB\t+\nC\t1\n";
        let b = Banners::parse(text);
        assert_eq!(b.managed, vec![("A".into(), Orig::Unset), ("B".into(), Orig::NoKey), ("C".into(), Orig::Value(1))]);
        assert_eq!(b.text(), text);
    }

    /// What couldn't be put back stays on the list, to be tried again; what was put back is off it, and so is an empty name.
    #[test]
    fn a_banner_that_cant_be_put_back_stays_on_the_list() {
        let mut b = Banners { managed: vec![("A".into(), Orig::Unset), ("B".into(), Orig::Value(1)), (String::new(), Orig::NoKey), ("C".into(), Orig::NoKey)] };
        let mut tried = Vec::new();
        b.put_back_with(|aumid, _| {
            tried.push(aumid.to_string());
            aumid != "B"
        });
        assert_eq!(tried, ["A", "B", "C"]);
        assert_eq!(b.managed, vec![("B".into(), Orig::Value(1))]);
        assert_eq!(b.text(), "B\t1\n");
    }

    #[test]
    fn asks_that_fail_are_made_again_ever_later() {
        let waits: Vec<u64> = (1..=8).map(|n| backoff(n).as_secs()).collect();
        assert_eq!(waits, [2, 4, 8, 16, 32, 60, 60, 60]);
        // Now, as the database counts it: after 2026, and before 2100.
        assert!((134_000_000_000_000_000..160_000_000_000_000_000).contains(&filetime_now()));
    }

    /// The kept connection rests on WAL mode letting each statement see what was committed since the last: a database like
    /// the notification platform's, written by another connection between two marks.
    #[test]
    fn a_kept_connection_sees_new_notifications() {
        let path = std::env::temp_dir().join(format!("pms-wpndb-test-{}.db", std::process::id()));
        let w = rusqlite::Connection::open(&path).unwrap();
        w.execute_batch(
            "pragma journal_mode = wal; \
             create table NotificationHandler (RecordId integer primary key, PrimaryId text); \
             create table Notification (Id integer, [Order] integer, HandlerId integer, Type text, Payload blob, ExpiryTime integer); \
             create table NotificationData (NotificationId integer, Key text, Value text); \
             insert into NotificationHandler values (7, 'Some.App_abc!App'); \
             insert into Notification values (1, 1, 7, 'toast', x'3c612f3e', 0);",
        )
        .unwrap();
        let mut db = Db { path: Some(path.clone()), conn: None, error: None };
        assert_eq!(db.mark(), Some((1, 1, 1)));
        w.execute_batch("insert into Notification values (2, 2, 7, 'toast', x'3c622f3e', 0); insert into NotificationData values (2, 'p', '0.5');").unwrap();
        assert_eq!(db.mark(), Some((2, 2, 2)));
        // A tile coming, and a toast that's past its time: neither's a toast to show, and the tile doesn't move the mark.
        w.execute_batch("insert into Notification values (3, 3, 7, 'tile', x'3c742f3e', 0); insert into Notification values (4, 4, 7, 'toast', x'3c632f3e', 5);").unwrap();
        assert_eq!(db.toasts().unwrap(), [(1, "Some.App_abc!App".to_string()), (2, "Some.App_abc!App".to_string())]);
        w.execute("delete from Notification where Id in (3, 4)", []).unwrap();
        assert_eq!(db.mark(), Some((2, 2, 2)));
        assert_eq!(db.payload(2).unwrap(), ("<b/>".to_string(), HashMap::from([("p".to_string(), "0.5".to_string())])));
        // One that's gone keeps the connection; and between asks it doesn't hold up a whole checkpoint (0: not busy).
        assert!(db.payload(9).is_err() && db.conn.is_some());
        w.execute("delete from Notification where Id = 1", []).unwrap();
        assert_eq!(w.query_row("pragma wal_checkpoint(truncate)", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        assert_eq!(db.mark(), Some((2, 1, 2)));
        drop((db, w));
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
    }
}
