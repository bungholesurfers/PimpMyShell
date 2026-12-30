//! What PimpMyShell fetches by way of pms-fetch.exe, a helper of its own, so that what comes from the internet (the HTTPS itself,
//! Twitch's preview pictures, decoded, playlists, downloads) is handled there rather than here. It's sandboxed when the settings
//! say (the strictest kind, and without windows or drawing too). Each process that fetches (the daemon, the settings) has its
//! own, started when first wanted.
//!
//! There are two kinds, each a process of its own, so that what doesn't go through the proxy never opens a way around it for what
//! does:
//! - **Through the proxy.** Sandboxed, it has no network of its own, and (the strictest kind) can't even listen on 127.0.0.1 for
//!   a relay, as the other helpers have: it asks here for each connection, on its pipe, and is handed a socket connected to the
//!   proxy, and only ever the proxy (relay::connected), which it asks for where it's going itself (its broker.rs).
//! - **Without one.** Sandboxed, it's given the internet itself (`internetClient`).
//!
//! Each is started again when its sandbox is switched on or off. Which proxy, and as whom, is said with each request.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::net::Use;
use crate::pipes::{Few, Mouth, next_line};
use crate::sandbox::Helper;

/// The program.
pub const FETCH: &str = "pms-fetch.exe";

/// What a fetch is to come back as.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// Only the status.
    Head,
    /// The bytes, up to the most asked for.
    Get,
    /// Only how it starts: the first bytes, as many as asked for, of however much there is. The rest isn't read.
    Start,
    /// The same, of a POST: what's after the address's `#` is its body, as plain text (TLCP's requests, iss/tlcp.rs).
    Post,
    /// A JPEG, as 8-bit RGB.
    Jpeg,
    /// A picture that's a PNG or a JPEG, as 8-bit RGB: what's transparent in it over a dark gray.
    Picture,
    /// The bytes, up to the most asked for, saying how far it's got as it goes.
    Download,
    /// A zip's one demo (a .lmp), unzipped there, up to the most asked for.
    Lmp,
    /// The bytes, up to the most asked for, handed over as they come rather than all at the end (`stream`): for a download too
    /// big to keep in memory, written to disk as it comes. Where they start in the whole file is said first, and it can start
    /// partway (a download carried on): what's after the address's `#` is where to start from.
    Stream,
}

/// What's handed over of a download that's `stream`ed, as it comes.
pub enum Streamed<'a> {
    /// The bytes that follow start this far into the whole file: where it was asked to start, if the server would, or at the
    /// beginning, if it sends the whole file instead. Said once, before any bytes.
    From(u64),
    /// The next of them.
    Bytes(&'a [u8]),
}

/// What came back: the HTTP status, the bytes, and for a picture its width and height. For a redirect that wasn't followed, the
/// bytes are where it goes.
pub struct Got {
    pub status: u16,
    pub body: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

/// What a failure begins with when it's what was fetched that's at fault (a zip with no demo in it, say), not the fetching: it
/// would be the same every time. pms-fetch's own `UNUSABLE`.
pub const UNUSABLE: &str = "unusable: ";

/// What every request of PimpMyShell's own says it is, its User-Agent (pms-fetch sends it): the settings' Network page says so.
pub fn agent() -> String {
    format!("PimpMyShell/{}", crate::version::CURRENT)
}

/// Every use that's fetched by way of it: any of them can be the one whose proxy a socket's connected to.
const USES: [Use; 7] = [Use::Live, Use::Video, Use::Downloads, Use::Updates, Use::Iss, Use::Weather, Use::Clouds];

/// What's heard about a fetch: how far a download's got, where a stream's bytes start and the next of them, and then how it went.
enum Heard {
    Progress(u64),
    From(u64),
    Chunk(Vec<u8>),
    Done(Result<Got, String>),
}

/// A fetch asked for and not yet answered: who's waiting for it (None once they've given up: what comes is read and dropped),
/// the most bytes its answer may bring, and how many of them a stream's brought so far.
struct Asked {
    back: Option<Sender<Heard>>,
    most: usize,
    streamed: usize,
}

/// The most bytes one piece of a stream may be: pms-fetch sends a quarter of a megabyte at a time.
const CHUNK_MOST: usize = 1 << 20;

type Waiting = HashMap<u64, Asked>;

/// The most bytes a picture can come back as: pms-fetch decodes none bigger than 1920 by 1920 (its MOST_SIDE), as 8-bit RGB.
const PICTURE_MOST: usize = 1920 * 1920 * 3;
/// The most a redirect that wasn't followed brings: where it goes (pms-fetch cuts it there).
const REDIRECT_MOST: usize = 4096;

/// The most bytes an answer to a fetch of `kind` for no more than `most` may bring. The helper's word for how many follow is
/// taken no further than this: sandboxed, it's what's handling what came from the internet, and one that had been taken over
/// mustn't be able to have the daemon set aside all the memory it likes.
fn most_back(kind: Kind, most: usize) -> usize {
    match kind {
        Kind::Jpeg | Kind::Picture => PICTURE_MOST,
        // A start is cut at the most asked for there, so it's no more than that here either.
        Kind::Head | Kind::Get | Kind::Start | Kind::Post | Kind::Download | Kind::Lmp | Kind::Stream => most,
    }
    .max(REDIRECT_MOST)
}

/// A helper that's running.
struct Running {
    child: pms_spawn::Child,
    to: Arc<Mouth>,
    waiting: Arc<Mutex<Waiting>>,
    /// Whether it was started sandboxed.
    sandboxed: bool,
    /// Its answers are no longer read (it said something it shouldn't have, or ended): it's to be started again.
    unheard: Arc<std::sync::atomic::AtomicBool>,
}

/// The two: [without a proxy, through one].
static RUNNING: Mutex<[Option<Running>; 2]> = Mutex::new([None, None]);
/// Held while one of the two is being started, which can take a while (its sandbox is set up first): by whoever's starting it,
/// and whoever else wants that one meanwhile. RUNNING isn't held then, so fetches by way of the other, or of this one once it's
/// up, don't wait for it. (Taken before RUNNING, never while holding it.)
static STARTING: [Mutex<()>; 2] = [Mutex::new(()), Mutex::new(())];
static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Fetches `url` for `what`, as `kind`: no more than `most` bytes, in no more than `patience`, after no more than `redirects`.
pub fn fetch(what: Use, kind: Kind, url: &str, patience: Duration, redirects: u32, most: usize) -> Result<Got, String> {
    // In the studio, the daemon fetches it: the studio has no proxy, nor its login.
    if crate::studio::inside() {
        return crate::studio::fetch(what, kind, url, patience, redirects, most);
    }
    fetch_showing(what, None, kind, url, patience, redirects, most, &|_, _| {}, &mut no_stream)
}

/// The same, as `session` goes through the proxy (net::route_as): for what one stream fetches, as that stream's somebody.
pub fn fetch_as(what: Use, session: &crate::net::Session, kind: Kind, url: &str, patience: Duration, redirects: u32, most: usize) -> Result<Got, String> {
    refused_in_the_studio()?;
    fetch_showing(what, Some(session), kind, url, patience, redirects, most, &|_, _| {}, &mut no_stream)
}

/// What only `fetch` does in the studio: anything else would go without the proxy, which the studio hasn't.
fn refused_in_the_studio() -> Result<(), String> {
    if crate::studio::inside() { Err("not from the studio: only a plain fetch, which the daemon makes".into()) } else { Ok(()) }
}

/// Downloads `url` for `what`, `size` bytes at most, after no more than `redirects`, saying how far it's got (`progress(got,
/// size)`) as it goes. What comes back is whatever was served: checking it's what it should be is the caller's. A redirect beyond
/// those it may follow comes back as its status, with where it goes as the body.
pub fn download(what: Use, url: &str, size: u64, redirects: u32, progress: &dyn Fn(u64, u64)) -> Result<Got, String> {
    refused_in_the_studio()?;
    let most = usize::try_from(size).map_err(|_| "too big")?;
    fetch_showing(what, None, Kind::Download, url, Duration::from_secs(600), redirects, most, &|got, _| progress(got, size), &mut no_stream)
}

/// Downloads `url` for `what` as it comes, handing it to `to` (`Streamed`) rather than keeping it: from `from` bytes into the file
/// on, if the server will (it says where it does start), `most` bytes at most, after no more than `redirects`. `to` failing (a
/// disk that's full) ends it there. The HTTP status, once it's all come; the bytes of one that isn't 200 or 206 aren't handed
/// over. What comes is whatever was served: checking it's what it should be is the caller's. An hour at most, and it gives up
/// only after two minutes without a byte.
pub fn stream(what: Use, url: &str, from: u64, most: u64, redirects: u32, to: &mut dyn FnMut(Streamed) -> Result<(), String>) -> Result<u16, String> {
    refused_in_the_studio()?;
    if url.contains('#') {
        return Err("an address with a # in it".into());
    }
    let most = usize::try_from(most).map_err(|_| "too big")?;
    let url = if from > 0 { format!("{url}#{from}") } else { url.to_string() };
    fetch_showing(what, None, Kind::Stream, &url, Duration::from_secs(3600), redirects, most, &|_, _| {}, to).map(|got| got.status)
}

/// What's handed a fetch that isn't a stream, if the helper streams it anyway: it isn't listened to.
fn no_stream(_: Streamed) -> Result<(), String> {
    Err("bytes that weren't asked for".into())
}

#[allow(clippy::too_many_arguments)]
fn fetch_showing(what: Use, session: Option<&crate::net::Session>, kind: Kind, url: &str, patience: Duration, redirects: u32, most: usize, progress: &dyn Fn(u64, u64), streamed: &mut dyn FnMut(Streamed) -> Result<(), String>) -> Result<Got, String> {
    if url.contains([' ', '\r', '\n']) {
        return Err("an address with a space in it".into());
    }
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (back, heard) = channel();
    let route = crate::net::route_as(what, session);
    let at = usize::from(route.is_some());
    let (to, waiting, unheard) = helper(at)?;
    let line = {
        let kind = match kind {
            Kind::Head => "head",
            Kind::Get => "get",
            Kind::Start => "start",
            Kind::Post => "post",
            Kind::Jpeg => "jpeg",
            Kind::Picture => "picture",
            Kind::Download => "download",
            Kind::Lmp => "lmp",
            Kind::Stream => "stream",
        };
        format!("{id} {kind} {} {redirects} {most} {} {url}\n", patience.as_secs().max(1), route.as_deref().unwrap_or("-"))
    };
    waiting.lock().map_err(|_| "the fetcher")?.insert(id, Asked { back: Some(back), most: most_back(kind, most), streamed: 0 });
    // One that ended since it was handed over here: whoever was waiting may have been told already, before this was among them.
    if unheard.load(std::sync::atomic::Ordering::Acquire) || to.stuck() || !to.say(line) {
        if let Ok(mut running) = RUNNING.lock()
            && running[at].as_ref().is_some_and(|r| Arc::ptr_eq(&r.to, &to))
        {
            stop(&mut running[at]);
        }
        return Err("the fetcher isn't listening".into());
    }
    // A download that's still coming in is still going: it's how long since anything was heard that counts.
    loop {
        let handed = match heard.recv_timeout(patience.min(Duration::from_secs(120)) + Duration::from_secs(5)) {
            Ok(Heard::Progress(got)) => {
                progress(got, most as u64);
                Ok(())
            }
            Ok(Heard::From(at)) => streamed(Streamed::From(at)),
            Ok(Heard::Chunk(bytes)) => streamed(Streamed::Bytes(&bytes)),
            Ok(Heard::Done(done)) => return done,
            Err(_) => {
                give_up(&waiting, &to, id);
                return Err("the fetcher didn't answer".into());
            }
        };
        if let Err(e) = handed {
            give_up(&waiting, &to, id);
            return Err(e);
        }
    }
}

/// The fetch `id` given up on: what comes for it is read and dropped, rather than kept for nobody (a download's progress with it),
/// and the helper's told (`cancel <id>`), so that it stops fetching it, rather than go on with a stream for up to an hour, and
/// with another beside it should it be tried again. Unless it's over already.
fn give_up(waiting: &Mutex<Waiting>, to: &Mouth, id: u64) {
    let going = waiting.lock().is_ok_and(|mut w| w.get_mut(&id).map(|asked| asked.back = None).is_some());
    if going {
        to.say(format!("cancel {id}\n"));
    }
}

/// Where to write to a helper, who's waiting for its answers, and whether they're no longer read.
type Reached = (Arc<Mouth>, Arc<Mutex<Waiting>>, Arc<std::sync::atomic::AtomicBool>);

/// The helper at `at` (RUNNING's), started if it isn't running, or isn't as the settings say now: where to write to it, who's
/// waiting for its answers, and whether they're no longer read.
fn helper(at: usize) -> Result<Reached, String> {
    let sandboxed = crate::sandbox::wanted(Helper::Fetch);
    let ready = || -> Result<Option<Reached>, String> {
        let mut running = RUNNING.lock().map_err(|_| "the fetcher")?;
        let slot = &mut running[at];
        if slot.as_mut().is_some_and(|r| r.sandboxed != sandboxed || r.unheard.load(std::sync::atomic::Ordering::Acquire) || r.child.try_wait().is_some()) {
            stop(slot);
        }
        Ok(slot.as_ref().map(|r| (r.to.clone(), r.waiting.clone(), r.unheard.clone())))
    };
    if let Some(running) = ready()? {
        return Ok(running);
    }
    let _starting = STARTING[at].lock().map_err(|_| "the fetcher")?;
    // Another may have started it while this waited.
    if let Some(running) = ready()? {
        return Ok(running);
    }
    let r = start(sandboxed, at == 1)?;
    let running = (r.to.clone(), r.waiting.clone(), r.unheard.clone());
    let mut all = RUNNING.lock().map_err(|_| "the fetcher")?;
    stop(&mut all[at]);
    all[at] = Some(r);
    Ok(running)
}

fn stop(slot: &mut Option<Running>) {
    if let Some(mut r) = slot.take() {
        r.child.kill();
        if let Ok(mut waiting) = r.waiting.lock() {
            for back in waiting.drain().filter_map(|(_, a)| a.back) {
                let _ = back.send(Heard::Done(Err("the fetcher was started again".into())));
            }
        }
    }
}

/// Starts one: for what goes through the proxy (`proxied`), or for what doesn't.
fn start(sandboxed: bool, proxied: bool) -> Result<Running, String> {
    let Some(exe) = crate::parts::path(FETCH).filter(|p| p.is_file()) else {
        crate::parts::found_missing(FETCH);
        return Err(format!("{FETCH} isn't there"));
    };
    // Sandboxed, the one for the proxy has no network of its own: it's handed its connections.
    let brokered = sandboxed && proxied;
    let container = if sandboxed {
        let made = crate::sandbox::container(Helper::Fetch, &[], !proxied);
        crate::sandbox::said(Helper::Fetch, made.as_ref().err().map_or("", String::as_str));
        Some(made?)
    } else {
        None
    };
    // Without windows or drawing only when sandboxed: switched off, the sandbox is all of it, so that a PC whose security software
    // won't have that still has a switch that brings fetching back.
    let mitigations = if sandboxed { pms_spawn::mitigate::USUAL | pms_spawn::mitigate::NO_WIN32K } else { pms_spawn::mitigate::USUAL };
    // An instrumented build (PGO training) lets it end by itself, as its input closes with whatever started it: killed with it, it
    // would never write what it recorded.
    let command = pms_spawn::Command::new(exe)
        .stdin(pms_spawn::Stdio::Piped)
        .stdout(pms_spawn::Stdio::Piped)
        .mitigations(mitigations)
        .power(crate::efficiency::flags(crate::efficiency::Part::Helpers))
        .ends_with_parent(!cfg!(pms_pgo));
    let mut child = match container {
        Some(c) => command.container(c),
        None => command,
    }
    .spawn()?;
    let (Some(to), Some(from)) = (child.stdin.take(), child.stdout.take()) else { return Err("the fetcher: no pipes".into()) };
    let to = Mouth::new(to, "the fetcher")?;
    let mut said = format!("agent {}\n", agent());
    if brokered {
        said.push_str("brokered\n");
    }
    to.say(said);
    let (to, waiting): (_, Arc<Mutex<Waiting>>) = (Arc::new(to), Arc::default());
    let sockets = brokered.then(|| (child.id(), to.clone()));
    let (answers, unheard) = (waiting.clone(), Arc::new(std::sync::atomic::AtomicBool::new(false)));
    let gone = unheard.clone();
    std::thread::spawn(move || {
        read_answers(from, &answers, sockets);
        gone.store(true, std::sync::atomic::Ordering::Release);
        // And whoever came between the two: from here on, one that comes sees that nobody's listening.
        nobody_answers(&answers);
    });
    let how = match (sandboxed, proxied) {
        (true, true) => ", sandboxed, for what goes through the proxy, with sockets from here to it",
        (true, false) => ", sandboxed, for what doesn't go through the proxy",
        (false, true) => ", for what goes through the proxy",
        (false, false) => "",
    };
    crate::log(format!("fetch: {FETCH} started{how}"));
    Ok(Running { child, to, waiting, sandboxed, unheard })
}

/// A socket connected to the proxy, for process `pid`, as relay::connected hands it over: to whichever use's proxy goes through
/// one now (there's one proxy, whoever it's asked as).
fn to_the_proxy(pid: u32) -> Result<String, String> {
    let what = USES.into_iter().find(|u| crate::net::route_for(*u).is_some()).ok_or("there's no proxy")?;
    crate::relay::connected(pid, what)
}

/// How many connections to the proxy may be being made for a helper at once: far more than it needs.
pub(crate) const CONNECTING: usize = 128;

/// Hands each answer to whoever's waiting for it, until the helper ends; then whoever's left is told. Brokered (its process id and
/// its stdin), it's also handed the sockets it asks for, each connected to the proxy.
fn read_answers(from: File, waiting: &Mutex<Waiting>, brokered: Option<(u32, Arc<Mouth>)>) {
    let mut from = BufReader::new(from);
    let connecting = Few::new(CONNECTING);
    // Nothing it says is longer than a line may be: it's no longer listened to then, as for anything else it shouldn't have said.
    while let Some(Some(line)) = next_line(&mut from) {
        let said = line.trim_end();
        if let Some(asked) = said.strip_prefix("socket ") {
            let Some((pid, to)) = &brokered else { break };
            let (asked, pid, to) = (asked.to_string(), *pid, to.clone());
            let Some(one) = connecting.another() else {
                to.say(format!("socket {asked} none\n"));
                continue;
            };
            // On a thread of its own: a proxy that's slow to answer holds up only this one.
            std::thread::spawn(move || {
                let _one = one;
                let said = match to_the_proxy(pid) {
                    Ok(hex) => format!("socket {asked} {hex}\n"),
                    Err(e) => {
                        crate::log(format!("fetch: no connection to the proxy: {e}"));
                        format!("socket {asked} none\n")
                    }
                };
                to.say(said);
            });
            continue;
        }
        let mut words = said.splitn(5, ' ');
        let Some(id) = words.next().and_then(|i| i.parse::<u64>().ok()) else { break };
        let heard = match (words.next(), words.next(), words.next(), words.next()) {
            (Some("failed"), ..) => Heard::Done(Err(said.splitn(3, ' ').nth(2).unwrap_or_default().to_string())),
            (Some("progress"), Some(got), ..) => {
                let Ok(got) = got.parse() else { break };
                Heard::Progress(got)
            }
            (Some("from"), Some(at), None, _) => {
                let Ok(at) = at.parse() else { break };
                Heard::From(at)
            }
            // The next piece of a stream: no bigger than a piece may be, and no more in all than its fetch may bring (and nothing
            // for one that was never asked for), or the helper's no longer listened to, as for an answer that says too much.
            (Some("chunk"), Some(length), None, _) => {
                let Ok(length) = length.parse::<usize>() else { break };
                let allowed = waiting.lock().ok().and_then(|mut w| {
                    let asked = w.get_mut(&id)?;
                    asked.streamed += length;
                    Some(asked.streamed <= asked.most)
                });
                if length > CHUNK_MOST || allowed != Some(true) {
                    crate::log(format!("fetch: {FETCH} said {length} bytes of a stream follow, more than it may send: not listening to it any more"));
                    break;
                }
                let mut body = vec![0; length];
                if from.read_exact(&mut body).is_err() {
                    break;
                }
                Heard::Chunk(body)
            }
            (Some(status), Some(length), Some(width), Some(height)) => {
                let (Ok(status), Ok(length), Ok(width), Ok(height)) = (status.parse(), length.parse::<usize>(), width.parse(), height.parse()) else { break };
                // No more than that fetch may bring, whatever the helper says (and nothing for one that was never asked for):
                // one that says more is no longer listened to, and is started again for the next fetch.
                let most = waiting.lock().ok().and_then(|w| w.get(&id).map(|a| a.most)).unwrap_or(0);
                if length > most {
                    crate::log(format!("fetch: {FETCH} said {length} bytes follow, where no more than {most} may: not listening to it any more"));
                    break;
                }
                let mut body = vec![0; length];
                if from.read_exact(&mut body).is_err() {
                    break;
                }
                // Something out there answered: the internet's there (outage.rs).
                crate::outage::got_through();
                Heard::Done(Ok(Got { status, body, width, height }))
            }
            _ => break,
        };
        let done = matches!(heard, Heard::Done(_));
        let Ok(mut w) = waiting.lock() else { break };
        let back = if done { w.remove(&id).and_then(|a| a.back) } else { w.get(&id).and_then(|a| a.back.clone()) };
        if let Some(back) = back {
            let _ = back.send(heard);
        }
    }
    nobody_answers(waiting);
}

/// Tells whoever's still waiting that the helper's ended.
fn nobody_answers(waiting: &Mutex<Waiting>) {
    if let Ok(mut waiting) = waiting.lock() {
        for back in waiting.drain().filter_map(|(_, a)| a.back) {
            let _ = back.send(Heard::Done(Err(format!("{FETCH} ended"))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// The helper's answers go to whoever asked; one that says more bytes follow than its fetch may bring isn't believed (nor
    /// read), and the helper's no longer listened to: everyone still waiting is told.
    #[test]
    fn a_helper_is_taken_at_its_word_only_so_far() {
        let (reader, mut writer) = std::io::pipe().unwrap();
        let from = File::from(std::os::windows::io::OwnedHandle::from(reader));
        let waiting: Arc<Mutex<Waiting>> = Arc::default();
        let (small, heard_small) = channel();
        let (picture, heard_picture) = channel();
        if let Ok(mut w) = waiting.lock() {
            w.insert(1, Asked { back: Some(small), most: most_back(Kind::Get, 10), streamed: 0 });
            w.insert(2, Asked { back: Some(picture), most: most_back(Kind::Jpeg, 10), streamed: 0 });
            w.insert(3, Asked { back: None, most: most_back(Kind::Get, 10), streamed: 0 });
        }
        let answers = waiting.clone();
        let reading = std::thread::spawn(move || read_answers(from, &answers, None));
        // One given up on is read, and dropped; a picture may be bigger than the bytes it came as.
        writer.write_all(b"3 200 2 0 0\nhi2 200 12 2 2\n0123456789ab").unwrap();
        let Ok(Heard::Done(Ok(got))) = heard_picture.recv() else { panic!("no picture") };
        assert_eq!((got.body.len(), got.width), (12, 2));
        // A gigabyte is more than a small fetch may bring (a redirect's where-to is the most it may): nothing more is read.
        writer.write_all(b"1 200 1000000000 0 0\n").unwrap();
        reading.join().unwrap();
        assert!(matches!(heard_small.recv(), Ok(Heard::Done(Err(e))) if e.ends_with("ended")));
        assert!(waiting.lock().unwrap().is_empty());
        assert_eq!(most_back(Kind::Get, 10), REDIRECT_MOST);
        assert_eq!(most_back(Kind::Download, 50 << 20), 50 << 20);
        // A page's start brings no more than was asked of it; a picture of either kind, as many pixels as the helper decodes.
        assert_eq!(most_back(Kind::Start, 8192), 8192);
        assert_eq!(most_back(Kind::Picture, 1 << 20), PICTURE_MOST);
    }

    /// A stream's pieces go to whoever asked, where they start first; and a helper that sends more than its fetch may bring, in
    /// pieces however small, is no longer listened to.
    #[test]
    fn a_stream_comes_in_pieces_and_no_more_of_them_than_asked_for() {
        let (reader, mut writer) = std::io::pipe().unwrap();
        let from = File::from(std::os::windows::io::OwnedHandle::from(reader));
        let waiting: Arc<Mutex<Waiting>> = Arc::default();
        let (back, heard) = channel();
        waiting.lock().unwrap().insert(7, Asked { back: Some(back), most: most_back(Kind::Stream, 10), streamed: 0 });
        // Not REDIRECT_MOST, as a stream's `most` is: the least that may be.
        waiting.lock().unwrap().get_mut(&7).unwrap().most = 10;
        let answers = waiting.clone();
        let reading = std::thread::spawn(move || read_answers(from, &answers, None));
        writer.write_all(b"7 from 1234\n7 chunk 4\nabcd7 chunk 3\nefg7 206 0 0 0\n").unwrap();
        assert!(matches!(heard.recv(), Ok(Heard::From(1234))));
        assert!(matches!(heard.recv(), Ok(Heard::Chunk(b)) if b == b"abcd"));
        assert!(matches!(heard.recv(), Ok(Heard::Chunk(b)) if b == b"efg"));
        assert!(matches!(heard.recv(), Ok(Heard::Done(Ok(got))) if got.status == 206 && got.body.is_empty()));
        let (back, heard) = channel();
        waiting.lock().unwrap().insert(8, Asked { back: Some(back), most: 10, streamed: 0 });
        writer.write_all(b"8 chunk 6\n0123458 chunk 6\n").unwrap();
        assert!(matches!(heard.recv(), Ok(Heard::Chunk(b)) if b.len() == 6));
        reading.join().unwrap();
        assert!(matches!(heard.recv(), Ok(Heard::Done(Err(e))) if e.ends_with("ended")), "twelve is more than ten");
    }

    /// A fetch given up on is dropped here, and the helper's told to stop it; one that's over isn't the helper's to hear of.
    #[test]
    fn a_fetch_given_up_on_is_cancelled_in_the_helper() {
        let (reader, writer) = std::io::pipe().unwrap();
        let (mut said, to) = (File::from(std::os::windows::io::OwnedHandle::from(reader)), Mouth::new(File::from(std::os::windows::io::OwnedHandle::from(writer)), "a test").unwrap());
        let waiting: Mutex<Waiting> = Mutex::default();
        let (back, _heard) = channel();
        waiting.lock().unwrap().insert(9, Asked { back: Some(back), most: 10, streamed: 0 });
        give_up(&waiting, &to, 9);
        give_up(&waiting, &to, 10);
        assert!(waiting.lock().unwrap()[&9].back.is_none(), "what comes for it is dropped");
        drop(to);
        let mut lines = String::new();
        said.read_to_string(&mut lines).unwrap();
        assert_eq!(lines, "cancel 9\n");
    }
}
