//! The internet's out: knowing that it is, and what's wrong, for the cable guy to come about it (tv/cable_guy.rs).
//!
//! - **Whether it's out**, Windows says (`GetNetworkConnectivityHint`, the same as its network icon goes by), so nothing's asked of
//!   anybody for it. It's an outage only if the internet was there earlier in this run, once it's been gone for `OUT_AFTER`, longer
//!   where the PC's just woken up; and not if a fetch of PimpMyShell's own has got through since (`got_through`): with Windows' test
//!   blocked, as some firewalls do, it says there's no internet for as long as there is.
//! - **What's wrong** (`Why`) is found from the inside out, on a thread, and looked at again every `AGAIN`: the cable or the Wi-Fi, an
//!   address, the router, a page to sign in on, a DNS server in the house; and if none of those, it's their end. Whether the router's
//!   there is asked as any PC on a network asks it, by ARP (`ResolveIpNetEntry2`): that goes no further than the house, so no proxy has
//!   a part in it. It's on the settings' Network page all the same.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::NetworkManagement::IpHelper::{GetNetworkConnectivityHint, MIB_IPNET_ROW2, ResolveIpNetEntry2};
use windows::Win32::Networking::WinSock::{NL_NETWORK_CONNECTIVITY_HINT, NetworkConnectivityLevelHintConstrainedInternetAccess, NetworkConnectivityLevelHintInternetAccess, NetworkConnectivityLevelHintLocalAccess, NetworkConnectivityLevelHintNone, SOCKADDR_INET};
use windows::Win32::System::Threading::{CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject};
use windows::core::{Owned, PCWSTR, w};

use crate::devices::Line;

/// How long the internet's gone before it's an outage, in seconds; and where the PC's just woken up, when it's gone for a while
/// anyway, and for how long after that it's so.
const OUT_AFTER: i64 = 8;
const OUT_AFTER_WAKING: i64 = 40;
const WAKING: i64 = 90;
/// How long it's back before it's over.
const BACK_AFTER: i64 = 3;
/// How often what's wrong is looked at again while it lasts.
const AGAIN: i64 = 15;
/// An outage shorter than this isn't worth a notification once it's over.
pub const WORTH_TELLING: i64 = 60;

/// What's wrong.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// Nothing's plugged in: the cable's out, or what's at the other end of it is off.
    Cable,
    /// The Wi-Fi's off, or out of reach.
    Wifi,
    /// The router hasn't given the PC an address.
    Address,
    /// The router doesn't answer.
    Router,
    /// There's a page to sign in on first, as a hotel has.
    SignIn,
    /// The house has a DNS server of its own, and it doesn't answer.
    Dns,
    /// It's all right as far as the router: it's past that.
    Theirs,
}

impl Why {
    pub const ALL: [Why; 7] = [Why::Cable, Why::Wifi, Why::Address, Why::Router, Why::SignIn, Why::Dns, Why::Theirs];

    /// Its name, for the studio to be told it by, and the logs.
    pub fn name(self) -> &'static str {
        match self {
            Why::Cable => "cable",
            Why::Wifi => "wifi",
            Why::Address => "address",
            Why::Router => "router",
            Why::SignIn => "sign-in",
            Why::Dns => "dns",
            Why::Theirs => "theirs",
        }
    }

    pub fn named(name: &str) -> Option<Why> {
        Why::ALL.into_iter().find(|w| w.name() == name)
    }
}

/// An outage: since when (seconds since 1970), and what's wrong, once that's known.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Out {
    pub since: i64,
    pub why: Option<Why>,
}

/// The one there is now, for the sets: in the daemon as it's found (`Watch`), in the studio as the daemon says.
static NOW: Mutex<Option<Out>> = Mutex::new(None);

pub fn now() -> Option<Out> {
    NOW.lock().ok().and_then(|n| *n)
}

pub fn set(out: Option<Out>) {
    if let Ok(mut n) = NOW.lock() {
        *n = out;
    }
}

/// When a fetch last got an answer from out there (seconds since 1970).
static THROUGH: AtomicI64 = AtomicI64::new(0);

/// A fetch of PimpMyShell's own got an answer: the internet's there, whatever Windows says.
pub fn got_through() {
    THROUGH.store(crate::iss::unix(), Ordering::Relaxed);
}

/// The event that has a running daemon pretend it's out for a while (`ask_daemon`).
const PRETEND_EVENT: PCWSTR = w!(r"Local\PimpMyShellCableGuy");
/// How long it's pretended for, and how much of that he takes to find out what's wrong.
const PRETEND: i64 = 40;
const PRETEND_LOOKS: i64 = 6;

/// Has a running daemon pretend the internet's out, for the cable guy to be seen without pulling the cable (the settings' TV page, `pms
/// cable-guy`): for `PRETEND` seconds, with something else wrong each time.
pub fn ask_daemon() -> Result<(), String> {
    let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PRETEND_EVENT) }
        .map_err(|_| if crate::daemon::running() { "the daemon that's running has no cable guy, or he's switched off, or there's no TV for him to come on".to_string() } else { "no daemon running".to_string() })?;
    let r = unsafe { SetEvent(ev) }.map_err(|e| e.to_string());
    unsafe { CloseHandle(ev) }.ok();
    r
}

/// What there is of the internet, as Windows says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Level {
    There,
    /// Behind a page to sign in on.
    SignIn,
    Gone,
    /// It doesn't say.
    Unsaid,
}

/// Whether the internet's there, as far as Windows knows.
pub fn online() -> bool {
    level() == Level::There
}

#[allow(non_upper_case_globals)]
fn level() -> Level {
    let mut hint = NL_NETWORK_CONNECTIVITY_HINT::default();
    if unsafe { GetNetworkConnectivityHint(&mut hint) }.0 != 0 {
        return Level::Unsaid;
    }
    match hint.ConnectivityLevel {
        NetworkConnectivityLevelHintInternetAccess => Level::There,
        NetworkConnectivityLevelHintConstrainedInternetAccess => Level::SignIn,
        NetworkConnectivityLevelHintLocalAccess | NetworkConnectivityLevelHintNone => Level::Gone,
        _ => Level::Unsaid,
    }
}

/// What `Watch::look` has to say, when it has something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum News {
    /// It's out.
    Out,
    /// What's wrong is known now, or it's something else than it was.
    Found(Why),
    /// It's back, after so many seconds; and what it was.
    Back(i64, Option<Why>),
    /// It was only pretended to be out (`ask_daemon`), with this wrong, and that's over.
    Pretended(Why),
}

/// Whether the internet's there, looked at every second or so.
#[derive(Default)]
struct Course {
    /// It's been there in this run.
    was_there: bool,
    gone_since: Option<i64>,
    back_since: Option<i64>,
    out: Option<Out>,
    looked: i64,
    woke: i64,
    /// Windows says it's gone, and a fetch got through: it isn't, until Windows has said it's there again.
    disbelieved: bool,
}

impl Course {
    fn look(&mut self, level: Level, through: i64, now: i64) -> Option<News> {
        // Not looked at for a while: the PC slept, or PimpMyShell was paused, or the clock was set. How it was meanwhile nobody knows, so an
        // outage doesn't count that time.
        let away = now - self.looked;
        if self.looked != 0 && !(0..=20).contains(&away) {
            self.woke = now;
            self.gone_since = self.gone_since.filter(|_| self.out.is_some()).or(self.gone_since.map(|_| now));
            self.back_since = None;
            if let Some(out) = &mut self.out {
                out.since += away;
            }
        }
        self.looked = now;
        match level {
            Level::There => self.disbelieved = false,
            Level::Unsaid => return None,
            Level::Gone | Level::SignIn => self.disbelieved |= self.gone_since.is_some_and(|since| through > since + 2),
        }
        if level == Level::There || self.disbelieved {
            self.was_there = true;
            self.gone_since = None;
            let out = self.out?;
            let back = *self.back_since.get_or_insert(now);
            if now - back < BACK_AFTER {
                return None;
            }
            (self.out, self.back_since) = (None, None);
            return Some(News::Back(back - out.since, out.why));
        }
        self.back_since = None;
        if !self.was_there || self.out.is_some() {
            return None;
        }
        let since = *self.gone_since.get_or_insert(now);
        let after = if self.woke != 0 && now - self.woke < WAKING { OUT_AFTER_WAKING } else { OUT_AFTER };
        if now - since < after {
            return None;
        }
        self.out = Some(Out { since, why: None });
        Some(News::Out)
    }

    /// What's wrong, as it was found: news if it's not what it was taken for.
    fn found(&mut self, why: Why) -> Option<News> {
        let out = self.out.as_mut()?;
        (out.why.replace(why) != Some(why)).then_some(News::Found(why))
    }
}

/// What was found of the line the internet came by, for what's wrong to be told from.
#[derive(Clone, Copy, Debug)]
struct Found {
    /// It's Wi-Fi.
    wifi: bool,
    /// There's something at the other end of the cable, or the Wi-Fi's on.
    up: bool,
    /// It has an address of a router's giving, and knows of a router.
    addressed: bool,
    router: bool,
    /// The house's own DNS server answers; and that's so where there's none.
    dns: bool,
}

impl Found {
    fn why(self, sign_in: bool) -> Why {
        match self {
            Found { up: false, wifi: true, .. } => Why::Wifi,
            Found { up: false, .. } => Why::Cable,
            _ if sign_in => Why::SignIn,
            Found { addressed: false, .. } => Why::Address,
            Found { router: false, .. } => Why::Router,
            Found { dns: false, .. } => Why::Dns,
            _ => Why::Theirs,
        }
    }
}

/// Whether somebody at `at` on the network `luid`'s on answers to it: ARP, or what IPv6 has for it.
fn answers(at: &SOCKADDR_INET, luid: u64) -> bool {
    let mut row = MIB_IPNET_ROW2 { Address: *at, ..Default::default() };
    row.InterfaceLuid.Value = luid;
    unsafe { ResolveIpNetEntry2(&mut row, None) }.0 == 0
}

/// Looks at the line the internet comes by (`which`; `was` is the one it came by, its LUID): a few seconds, if nobody answers.
fn find(was: Option<u64>) -> Option<Found> {
    let lines = crate::devices::lines();
    let line = which(&lines, was)?;
    let addressed = line.up && line.addressed && !line.routers.is_empty();
    let router = addressed && line.routers.iter().any(|r| answers(r, line.luid));
    let dns = !router || line.dns.is_empty() || line.dns.iter().any(|d| answers(d, line.luid));
    Some(Found { wifi: line.wifi, up: line.up, addressed, router, dns })
}

/// The line to look at: the one it came by (`was`), or whichever's the likeliest if that's gone; and if that's down while another's up with
/// a router, that other one, as the PC's gone over to it since (from Wi-Fi to a cable, say).
fn which(lines: &[Line], was: Option<u64>) -> Option<&Line> {
    let best = likeliest(lines);
    let elsewhere = best.is_some_and(|l| l.up && !l.routers.is_empty());
    was.and_then(|luid| lines.iter().find(|l| l.luid == luid)).filter(|l| l.up || !elsewhere).or(best)
}

/// The line the internet comes by: one that's up, with a router, if there's one.
fn likeliest(lines: &[Line]) -> Option<&Line> {
    lines.iter().min_by_key(|l| (!l.up, l.routers.is_empty(), l.metric))
}

/// What's found by the thread that's looking, for the daemon to take: `BUSY` while there's one.
static FOUND: Mutex<Option<Why>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

/// The daemon's watch on the internet.
#[derive(Default)]
pub struct Watch {
    course: Course,
    /// The line it came by, while it was there; and when that was last looked at.
    line: Option<u64>,
    lined: i64,
    asked: i64,
    /// What asks for it to be pretended, while there's somebody to be told; since when it is, and how many times it's been.
    pretend: Option<Owned<HANDLE>>,
    pretending: Option<i64>,
    pretended: usize,
}

impl Watch {
    /// Looks at how it is, every second or so: news, when there's some. `now()` has it too.
    pub fn look(&mut self) -> Option<News> {
        let (now, level) = (crate::iss::unix(), level());
        let news = self.course.look(level, THROUGH.load(Ordering::Relaxed), now);
        if self.pretend.is_none() {
            self.pretend = unsafe { CreateEventW(None, false, false, PRETEND_EVENT) }.ok().map(|e| unsafe { Owned::new(e) });
        }
        if self.pretend.as_ref().is_some_and(|e| unsafe { WaitForSingleObject(**e, 0) } == WAIT_OBJECT_0) && self.pretending.is_none() {
            self.pretending = Some(now);
        }
        // The real thing comes before a pretended one.
        if self.course.out.is_some() {
            self.pretending = None;
        }
        if let Some(since) = self.pretending {
            let why = Why::ALL[self.pretended % Why::ALL.len()];
            if (0..PRETEND).contains(&(now - since)) {
                set(Some(Out { since, why: (now - since >= PRETEND_LOOKS).then_some(why) }));
                return news;
            }
            self.pretending = None;
            self.pretended += 1;
            set(None);
            return Some(News::Pretended(why));
        }
        if let Some(out) = self.course.out {
            if now - self.asked >= AGAIN && !BUSY.swap(true, Ordering::AcqRel) {
                self.asked = now;
                let (line, sign_in) = (self.line, level == Level::SignIn);
                std::thread::spawn(move || {
                    let why = find(line).map(|f| f.why(sign_in));
                    if let Ok(mut found) = FOUND.lock() {
                        *found = why;
                    }
                    BUSY.store(false, Ordering::Release);
                });
            }
            let why = FOUND.lock().ok().and_then(|mut f| f.take());
            let found = why.and_then(|w| self.course.found(w));
            set(self.course.out.or(Some(out)));
            return news.or(found);
        }
        self.asked = 0;
        if let Ok(mut found) = FOUND.lock() {
            *found = None;
        }
        // Which line it is, now and then while it's there: it can't be asked afterwards.
        if level == Level::There && (self.line.is_none() || now - self.lined > 600) {
            self.lined = now;
            self.line = likeliest(&crate::devices::lines()).map(|l| l.luid);
        }
        set(None);
        news
    }

    /// PimpMyShell's paused: nobody's told of one meanwhile, and one that goes on through it is known afterwards.
    pub fn pause(&mut self) {
        (self.pretend, self.pretending) = (None, None);
        set(None);
    }

    /// Nobody's to be told: forgets it all, and there's no outage.
    pub fn rest(&mut self) {
        if self.course.looked != 0 {
            *self = Watch { pretended: self.pretended, ..Watch::default() };
            set(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A course told `levels`, each for so many seconds from 1000 on, and what it said when.
    fn course(levels: &[(Level, i64)]) -> Vec<(i64, News)> {
        let (mut c, mut now, mut said) = (Course::default(), 1000, Vec::new());
        for (level, seconds) in levels {
            for _ in 0..*seconds {
                said.extend(c.look(*level, 0, now).map(|n| (now - 1000, n)));
                now += 1;
            }
        }
        said
    }

    #[test]
    fn its_out_once_its_been_gone_a_while_and_back_once_its_stayed() {
        use Level::*;
        assert_eq!(course(&[(There, 10), (Gone, 100), (There, 10)]), [(10 + OUT_AFTER, News::Out), (110 + BACK_AFTER, News::Back(100, None))]);
        // A moment's nothing, and neither is one that was never there in this run.
        assert_eq!(course(&[(There, 10), (Gone, OUT_AFTER), (There, 10)]), []);
        assert_eq!(course(&[(Gone, 500)]), []);
        // Windows not saying is neither.
        assert_eq!(course(&[(There, 10), (Unsaid, 500), (There, 5)]), []);
        // Back for a second in the middle of it: the same outage.
        assert_eq!(course(&[(There, 10), (Gone, 50), (There, 1), (Gone, 49), (There, 10)]), [(10 + OUT_AFTER, News::Out), (110 + BACK_AFTER, News::Back(100, None))]);
        // A page to sign in on is an outage too, till it's been signed in on.
        assert_eq!(course(&[(There, 10), (SignIn, 20)]), [(10 + OUT_AFTER, News::Out)]);
    }

    #[test]
    fn a_pc_thats_waking_up_gets_longer_to_find_its_network() {
        let mut c = Course::default();
        assert_eq!(c.look(Level::There, 0, 1000), None);
        // Eight hours on, and Wi-Fi takes half a minute to come back.
        let woke = 1000 + 8 * 3600;
        assert!((0..OUT_AFTER_WAKING).all(|s| c.look(Level::Gone, 0, woke + s).is_none()));
        assert_eq!(c.look(Level::Gone, 0, woke + OUT_AFTER_WAKING), Some(News::Out));
        assert_eq!(c.out.unwrap().since, woke, "it isn't said to have been out all night");
    }

    #[test]
    fn an_outage_doesnt_count_the_time_nobody_looked() {
        // One that's been out for 50 s at the last look, at 1060.
        let out = || {
            let mut c = Course::default();
            c.look(Level::There, 0, 1009);
            assert_eq!((1010..=1060).filter_map(|now| c.look(Level::Gone, 0, now)).collect::<Vec<_>>(), [News::Out]);
            c
        };
        let back = |c: &mut Course, from: i64| (from..from + 60).find_map(|now| c.look(Level::There, 0, now));
        // Asleep for eight hours, and it's there on waking; or not till 20 s later.
        let woke = 1060 + 8 * 3600;
        assert_eq!(back(&mut out(), woke), Some(News::Back(50, None)));
        let mut c = out();
        (woke..woke + 20).for_each(|now| assert_eq!(c.look(Level::Gone, 0, now), None));
        assert_eq!(back(&mut c, woke + 20), Some(News::Back(70, None)));
        // Asleep just as it had come back.
        let mut c = out();
        assert_eq!(c.look(Level::There, 0, 1061), None);
        assert_eq!(back(&mut c, woke), Some(News::Back(51, None)));
        // The clock set back an hour.
        assert_eq!(back(&mut out(), 1060 - 3600), Some(News::Back(50, None)));
    }

    #[test]
    fn whats_wrong_is_looked_for_where_the_pc_has_gone_over_to() {
        let line = |luid: u64, up: bool, router: bool| Line { luid, wifi: luid == 1, up, addressed: up, routers: vec![SOCKADDR_INET::default(); router.into()], dns: Vec::new(), metric: luid as u32 };
        let looked_at = |lines: &[Line], was: Option<u64>| which(lines, was).map(|l| l.luid);
        // It came by Wi-Fi, which is off now that the cable's in.
        assert_eq!(looked_at(&[line(1, false, false), line(2, true, true)], Some(1)), Some(2));
        // It's off, and there's nothing else to go by: that's what's wrong.
        assert_eq!(looked_at(&[line(1, false, false), line(2, false, false)], Some(1)), Some(1));
        assert_eq!(looked_at(&[line(1, false, false), line(2, true, false)], Some(1)), Some(1));
        // On, it's the one, whatever else there is; and gone, or never known, it's the likeliest.
        assert_eq!(looked_at(&[line(1, true, true), line(2, true, true)], Some(2)), Some(2));
        assert_eq!(looked_at(&[line(1, false, false), line(2, true, true)], Some(3)), Some(2));
        assert_eq!(looked_at(&[line(1, false, false), line(2, true, true)], None), Some(2));
        assert_eq!(looked_at(&[], Some(1)), None);
    }

    #[test]
    fn windows_isnt_believed_over_a_fetch_that_got_through() {
        let mut c = Course::default();
        c.look(Level::There, 0, 1000);
        for now in 1001..1005 {
            assert_eq!(c.look(Level::Gone, 990, now), None);
        }
        // It got through at 1004, with Windows saying there's none: there never was an outage, however long it goes on saying so.
        assert!((1005..1500).all(|now| c.look(Level::Gone, 1004, now).is_none()) && c.out.is_none());
        // Once Windows has seen it again it's believed again.
        c.look(Level::There, 1004, 1500);
        assert_eq!((1501..1520).find_map(|now| c.look(Level::Gone, 1004, now)), Some(News::Out));
        // One that gets through in the middle of an outage ends it.
        assert_eq!((1520..1530).find_map(|now| c.look(Level::Gone, 1519, now)), Some(News::Back(19, None)));
    }

    #[test]
    fn whats_wrong_is_the_first_thing_thats_wrong_from_the_pc_out() {
        let fine = Found { wifi: false, up: true, addressed: true, router: true, dns: true };
        assert_eq!(fine.why(false), Why::Theirs);
        assert_eq!(fine.why(true), Why::SignIn);
        assert_eq!(Found { dns: false, ..fine }.why(false), Why::Dns);
        assert_eq!(Found { router: false, dns: false, ..fine }.why(false), Why::Router);
        assert_eq!(Found { addressed: false, router: false, ..fine }.why(false), Why::Address);
        assert_eq!(Found { up: false, addressed: false, router: false, ..fine }.why(true), Why::Cable);
        assert_eq!(Found { wifi: true, up: false, ..fine }.why(false), Why::Wifi);
        for why in Why::ALL {
            assert_eq!(Why::named(why.name()), Some(why));
        }
        // It's said once, and again when it's something else.
        let mut c = Course { out: Some(Out { since: 0, why: None }), ..Course::default() };
        assert_eq!([Why::Router, Why::Router, Why::Theirs].map(|w| c.found(w)), [Some(News::Found(Why::Router)), None, Some(News::Found(Why::Theirs))]);
    }

    /// This PC's own line, as it's found: what Windows says of the internet, and whether the router answers. Nothing of it's an
    /// address. `cargo test --release -p pms this_pcs_line -- --ignored --nocapture`.
    #[test]
    #[ignore = "asks this PC's own network"]
    fn this_pcs_line() {
        let began = std::time::Instant::now();
        let said = level();
        println!("Windows says {said:?} ({} us)", began.elapsed().as_micros());
        let lines = crate::devices::lines();
        for l in &lines {
            println!("a line: up {} wifi {} addressed {} routers {} DNS servers in the house {} metric {}", l.up, l.wifi, l.addressed, l.routers.len(), l.dns.len(), l.metric);
        }
        let began = std::time::Instant::now();
        println!("{:?} ({} ms)", find(likeliest(&lines).map(|l| l.luid)).map(|f| (f, f.why(false))), began.elapsed().as_millis());
    }
}
