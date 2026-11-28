//! The favorites' own pictures, the ones Twitch shows beside a channel's name: for the card that says somebody's gone live, the
//! remotes, and the settings' list (`[twatch] faces`).
//!
//! Where a channel's picture is, is said on its public page, www.twitch.tv/<name>: only the start of it is read (pms-fetch's
//! `start`), for the one line that says so, and the picture itself then comes from Twitch's CDN, at its smallest. No account, no
//! API, no key. Both go the way the looks at who's live do (`Use::Live`: the same switch for the proxy, the same somebody through
//! it), and both are opened in pms-fetch.exe, away from here: what comes back is plain pixels, which are checked against their
//! size, cut square, made small, and written as a PNG made here. So the files Explorer and the settings open were never anybody
//! else's (`pms_tap::face` says where they are).
//!
//! It's a good neighbor about it. Nothing for the first 20 seconds; then one favorite at a time, 5 seconds apart at the least: those
//! with no picture yet, in your order, then those whose picture is 14 days old. A favorite with nothing to fetch is written down
//! as that (an empty `<name>.none`), and isn't asked about for 14 days either. One that fails waits 6 hours, and each failure in
//! a row makes the next fetch of anybody's wait longer, a minute and then twice as long each time up to an hour, so a PC with no
//! internet doesn't go down the whole list. Nobody's told about a failure but the log, which names nobody.
//!
//! Twitch's page for a channel it hasn't been asked about in a while comes back as its page for nobody in particular, the first
//! time (seen 2026-11-27: the same channel has its own a few seconds later). So a page that says nothing of its channel is asked
//! for once more, half a minute on, before it's believed.
//!
//! It all happens on a thread of its own: the sets' thread, and the looks at who's live, never wait for it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use crate::fetch::Kind;
use crate::net::Use;

/// How long after it starts (with the daemon, or when the setting's switched on) before the first is fetched.
const FIRST: Duration = Duration::from_secs(20);
/// The least time between two favorites.
const GAP: Duration = Duration::from_secs(5);
/// And after a failure: this, and twice as long for each more in a row, up to MOST_GAP.
const FAILED_GAP: Duration = Duration::from_secs(60);
const MOST_GAP: Duration = Duration::from_secs(60 * 60);
/// How old a picture (or the note that there's none) gets before it's fetched again.
const STALE: Duration = Duration::from_secs(14 * 24 * 60 * 60);
/// How long a favorite whose fetch failed is left alone.
const RETRY: Duration = Duration::from_secs(6 * 60 * 60);
/// How long after a page that said nothing of its channel the page is asked for once more.
const SECOND_LOOK: Duration = Duration::from_secs(30);
/// How long the list has to have been as it is before the pictures of those no longer on it are deleted: a list that's being
/// written again, or one that was empty for a moment, costs nobody their picture.
const SETTLED: Duration = Duration::from_secs(30);
/// How often the folder's looked at again, for what's been deleted from it by hand.
const LOOK_AGAIN: Duration = Duration::from_secs(60 * 60);
/// How much of a channel's page is read: the line that says where its picture is has been seen as far in as 2.5 KB, among the
/// others like it, in no order. The page is about 240 KB.
const PAGE_START: usize = 16 * 1024;
/// The most a picture's file may be: one of 300 by 300 is some tens of KB.
const PICTURE_MOST: usize = 1 << 20;
/// How long each request may take.
const PATIENCE: Duration = Duration::from_secs(20);
/// How big a picture is kept, each way, in pixels: Twitch's smallest that's enough for a card's 32 by 32 on a display at 200%.
pub const SIDE: usize = 70;
/// The biggest picture taken from the helper, each way: what it decodes at the most (its MOST_SIDE).
const MOST_SIDE: usize = 1920;

/// Twitch's pictures of channels: where they all are, the folders they're in (a channel's own, and the ones Twitch gives a
/// channel that has none), and the two sizes asked for.
const CDN: &str = "https://static-cdn.jtvnw.net/";
const FOLDERS: [&str; 2] = ["jtv_user_pictures/", "user-default-pictures-uv/"];
const FULL: &str = "-300x300.";
const SMALL: &str = "-70x70.";

/// One fetch at a time, and nothing else in the folder meanwhile, whichever thread it is: one that was told to stop finishes what
/// it's fetching first, and the next may have started by then.
static ONE: Mutex<()> = Mutex::new(());

/// What's kept between the thread and whoever keeps it: the favorites as they are now, and whether it's to stop.
#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    favorites: Mutex<Vec<String>>,
}

/// The favorites' pictures, kept up to date while there's a Twatch TV and the settings say so.
#[derive(Default)]
pub struct Faces {
    running: Option<Arc<Shared>>,
}

impl Faces {
    /// Keeps the pictures of `favorites`; or (None: the setting's off) keeps none up to date any more. Every second or so.
    pub fn keep(&mut self, favorites: Option<&[String]>) {
        let Some(favorites) = favorites else { return self.stop() };
        // Its thread only ends by itself in a panic (the hook has said what and where): started again, a few times a run at most.
        static RESTARTS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if self.running.as_ref().is_some_and(|shared| Arc::strong_count(shared) == 1) && RESTARTS.fetch_add(1, Ordering::Relaxed) < 5 {
            self.running = None;
            crate::log("Twatch TV: the thread that fetches the favorites' pictures stopped; starting it again");
        }
        let shared = self.running.get_or_insert_with(|| {
            let shared = Arc::new(Shared::default());
            let mine = shared.clone();
            // If it can't be started there are no pictures, which is how it was before there were any.
            let _ = std::thread::Builder::new().name("twatch faces".into()).spawn(move || run(&mine));
            shared
        });
        if let Ok(mut list) = shared.favorites.lock()
            && *list != favorites
        {
            *list = favorites.to_vec();
        }
    }

    /// Nothing more is fetched. What's being fetched this moment is let finish, and isn't waited for.
    pub fn stop(&mut self) {
        if let Some(shared) = self.running.take() {
            shared.stop.store(true, Ordering::Relaxed);
        }
    }
}

impl Drop for Faces {
    fn drop(&mut self) {
        self.stop();
    }
}

/// How a fetch went.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Outcome {
    /// There's a picture, and it's saved.
    Saved,
    /// Twitch's page said nothing of the channel.
    Nobody,
    Failed,
}

/// Who's fetched when: all of what's decided, with no clock, file or net of its own.
#[derive(Default)]
struct Book {
    favorites: Vec<String>,
    /// For each: whether it can have a file at all (`pms_tap::face_name`), and when its picture was saved, or found not to be
    /// (its file's time). None: never.
    named: Vec<bool>,
    saved: Vec<Option<SystemTime>>,
    /// When fetching one last failed, and when one's page last said nothing of it: by handle, so that a list written again
    /// forgets neither.
    failed: HashMap<String, Instant>,
    doubted: HashMap<String, Instant>,
    /// When the last fetch ended, and how many have failed in a row.
    last: Option<Instant>,
    failures: u32,
    /// When the list last changed, and whether the folder's been tidied since.
    changed: Option<Instant>,
    tidied: bool,
}

/// The least time before the next fetch, after `failures` in a row.
fn gap(failures: u32) -> Duration {
    match failures {
        0 => GAP,
        n => (FAILED_GAP * (1 << (n - 1).min(10))).min(MOST_GAP),
    }
}

impl Book {
    /// The list is `favorites` now: nothing's known of their files until they're looked at (`saved`).
    fn list(&mut self, favorites: Vec<String>, at: Instant) {
        self.named = favorites.iter().map(|h| super::live::valid(h) && pms_tap::face_name(h).is_some()).collect();
        self.saved = vec![None; favorites.len()];
        self.favorites = favorites;
        (self.changed, self.tidied) = (Some(at), false);
        self.failed.retain(|h, _| self.favorites.contains(h));
        self.doubted.retain(|h, _| self.favorites.contains(h));
    }

    /// Whether it's time to delete what's in the folder for those no longer on the list: once, when the list has been as it is
    /// for a while.
    fn tidy_now(&mut self, at: Instant) -> bool {
        let due = !self.tidied && self.changed.is_some_and(|c| at.duration_since(c) >= SETTLED);
        self.tidied |= due;
        due
    }

    /// The favorite to fetch now, if any: one with no picture and no note that there's none, the first in the list; or else the
    /// one whose picture (or note) is the oldest of those gone stale. Nobody before `started` is FIRST ago, nor too soon after
    /// the last fetch, and never one that failed, or whose page said nothing, too short a while ago.
    fn next(&self, started: Instant, now: SystemTime, at: Instant) -> Option<usize> {
        if at.duration_since(started) < FIRST || self.last.is_some_and(|l| at.duration_since(l) < gap(self.failures)) {
            return None;
        }
        let waits = |h: &String| self.failed.get(h).is_some_and(|f| at.duration_since(*f) < RETRY) || self.doubted.get(h).is_some_and(|d| at.duration_since(*d) < SECOND_LOOK);
        // A file from the future (the clock's been put back) is as good as new, until the clock has caught up with it.
        let age = |saved: SystemTime| now.duration_since(saved).unwrap_or(Duration::ZERO);
        let due = (0..self.favorites.len()).filter(|i| self.named[*i] && !waits(&self.favorites[*i]) && self.saved[*i].is_none_or(|s| age(s) >= STALE));
        due.min_by_key(|i| (self.saved[*i].is_some(), std::cmp::Reverse(self.saved[*i].map(age)), *i))
    }

    /// The fetch of `handle` came to `outcome`. True if that's the second page in a row to say nothing of the channel: there's
    /// nothing to fetch, which is to be written down (and, here, is: nobody asks again until that's stale).
    fn done(&mut self, handle: &str, outcome: Outcome, now: SystemTime, at: Instant) -> bool {
        self.last = Some(at);
        self.failures = if outcome == Outcome::Failed { self.failures + 1 } else { 0 };
        let nobody = outcome == Outcome::Nobody && self.doubted.contains_key(handle);
        match outcome {
            Outcome::Saved => {}
            Outcome::Nobody if !nobody => {
                self.doubted.insert(handle.to_string(), at);
                return false;
            }
            Outcome::Nobody => {}
            Outcome::Failed => {
                self.failed.insert(handle.to_string(), at);
                return false;
            }
        }
        self.failed.remove(handle);
        self.doubted.remove(handle);
        if let Some(i) = self.favorites.iter().position(|f| f == handle) {
            self.saved[i] = Some(now);
        }
        nobody
    }
}

/// The address a channel's page gives for its picture, read off the page's start: what its `og:image` line says. Whatever that is:
/// `sizes` says whether it's a picture of a channel.
fn address(page: &str) -> Option<&str> {
    page.split('<').find_map(|tag| {
        // A line cut off where the start ends is no line.
        let (tag, _) = tag.split_once('>')?;
        let said = tag.strip_prefix("meta").filter(|rest| rest.starts_with(char::is_whitespace))?;
        (attribute(said, "property") == Some("og:image")).then(|| attribute(said, "content")).flatten()
    })
}

/// What `name="..."` (or `'...'`) says in a tag's insides.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    tag.match_indices(name).find_map(|(at, _)| {
        let quoted = tag[at + name.len()..].strip_prefix('=')?;
        let quote = quoted.chars().next().filter(|q| ['"', '\''].contains(q))?;
        // The name itself, not the end of a longer one.
        tag[..at].ends_with(char::is_whitespace).then(|| quoted[1..].split_once(quote).map(|(value, _)| value)).flatten()
    })
}

/// The addresses to ask for the picture at `address`: the small one, and the one the page gave, for where there's no small one.
/// None unless it's one of Twitch's pictures of a channel, and nothing else: on its CDN, in one of the two folders, named
/// `<something>-profile_image-300x300.png` (or .jpg, .jpeg; older ones have a run of hex before the size), in letters, digits,
/// hyphens and underlines only. Twitch's own logo, which is what a page for nobody has, isn't one.
fn sizes(address: &str) -> Option<[String; 2]> {
    let name = address.strip_prefix(CDN)?;
    let (folder, name) = FOLDERS.iter().find_map(|f| name.strip_prefix(f).map(|name| (f, name)))?;
    let (stem, kind) = name.rsplit_once(FULL)?;
    let (who, mark) = stem.rsplit_once("-profile_image")?;
    let ordinary = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    let hex = mark.is_empty() || mark.strip_prefix('-').is_some_and(|hex| (1..=40).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit()));
    ((1..=80).contains(&who.len()) && who.bytes().all(ordinary) && hex && ["png", "jpg", "jpeg"].contains(&kind)).then(|| [format!("{CDN}{folder}{stem}{SMALL}{kind}"), address.to_string()])
}

/// What asking Twitch about a favorite came to: its picture, as 8-bit RGB with its width and height, or a page that says nothing
/// of a channel by that name.
enum Found {
    Picture(Vec<u8>, usize, usize),
    Nobody,
}

/// Asks Twitch for `handle`'s picture: the start of its page for where that is, then the picture, the small one if there is one.
/// All of it in pms-fetch.exe; what comes back is plain pixels, checked here against the size they came with.
fn fetched(handle: &str) -> Result<Found, String> {
    let page = crate::fetch::fetch(Use::Live, Kind::Start, &format!("{}{handle}", super::CHANNEL_PAGE), PATIENCE, 0, PAGE_START)?;
    match page.status {
        200 => {}
        // A name that's been given up for another, or that nobody has.
        301 | 302 | 404 => return Ok(Found::Nobody),
        other => return Err(format!("its page: HTTP {other}")),
    }
    let Some(sizes) = address(&String::from_utf8_lossy(&page.body)).and_then(sizes) else { return Ok(Found::Nobody) };
    let mut status = 0;
    for url in &sizes {
        let got = crate::fetch::fetch(Use::Live, Kind::Picture, url, PATIENCE, 0, PICTURE_MOST)?;
        status = got.status;
        if status == 200 {
            let sized = (1..=MOST_SIDE).contains(&got.width) && (1..=MOST_SIDE).contains(&got.height) && got.body.len() == got.width * got.height * 3;
            return if sized { Ok(Found::Picture(got.body, got.width, got.height)) } else { Err("a picture that isn't the size it says".into()) };
        }
    }
    Err(format!("its picture: HTTP {status}"))
}

/// `rgb`, `width` by `height`, as a square no more than `side` each way: its middle, if it isn't square, and each pixel the
/// average of those it stands for, if it's bigger. What comes back is the pixels, and how many there are each way.
fn fitted(rgb: &[u8], width: usize, height: usize, side: usize) -> (Vec<u8>, usize) {
    let square = width.min(height);
    let (left, top) = ((width - square) / 2, (height - square) / 2);
    let out = square.min(side);
    let mut fit = Vec::with_capacity(out * out * 3);
    for y in 0..out {
        let rows = top + y * square / out..top + ((y + 1) * square / out).max(y * square / out + 1);
        for x in 0..out {
            let columns = left + x * square / out..left + ((x + 1) * square / out).max(x * square / out + 1);
            let mut sum = [0usize; 3];
            for row in rows.clone() {
                for p in rgb[(row * width + columns.start) * 3..(row * width + columns.end) * 3].as_chunks::<3>().0 {
                    sum = [sum[0] + usize::from(p[0]), sum[1] + usize::from(p[1]), sum[2] + usize::from(p[2])];
                }
            }
            let n = rows.len() * columns.len();
            fit.extend(sum.map(|s| ((s + n / 2) / n) as u8));
        }
    }
    (fit, out)
}

/// `rgb`, `side` by `side`, as a PNG: the file that's kept.
fn png(rgb: &[u8], side: usize) -> Result<Vec<u8>, String> {
    if side == 0 || rgb.len() != side * side * 3 {
        return Err("a picture that isn't the size it says".into());
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, side as u32, side as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().and_then(|mut w| w.write_image_data(rgb)).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The files a favorite has in the pictures' folder, given where its picture is kept (`pms_tap::face_file`, which is the one
/// that says): the note that it has none, `<handle>.none`, and what its picture is written as before it has that name,
/// `<handle>.png.<this process's number>.tmp`.
fn beside(picture: &Path) -> (PathBuf, PathBuf) {
    (picture.with_extension("none"), picture.with_extension(format!("png.{}.tmp", std::process::id())))
}

/// Writes its picture to `file`, whole (Explorer may be opening the one that's there), and takes away the note that it has none.
fn save(file: &Path, png: &[u8]) -> std::io::Result<()> {
    let (none, tmp) = beside(file);
    std::fs::create_dir_all(pms_tap::faces_dir())?;
    std::fs::write(&tmp, png)?;
    std::fs::rename(&tmp, file).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    let _ = std::fs::remove_file(none);
    Ok(())
}

/// Notes that the favorite whose picture would be `file` has none to fetch. One it had before stays: a channel that's gone for a
/// while, or a page of Twitch's that's changed, takes nobody's picture away.
fn note_none(file: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(pms_tap::faces_dir())?;
    std::fs::write(beside(file).0, b"")
}

/// When the picture at `file` was saved, or when it was noted that there's none, whichever's later.
fn saved(file: &Path) -> Option<SystemTime> {
    [file.to_path_buf(), beside(file).0].iter().filter_map(|f| std::fs::metadata(f).ok().filter(|m| m.is_file())?.modified().ok()).max()
}

/// Whether the file called `name` in the pictures' folder is one of ours with nobody to be for: a picture (`<handle>.png`) or the
/// note that there's none (`<handle>.none`) of somebody who isn't one of `favorites`; or what a write that never finished left
/// (`<handle>.png.<a process's number>.tmp`), unless it's `process`'s own. Anything else there isn't ours, and stays.
fn stray(name: &str, favorites: &[String], process: u32) -> bool {
    let ours = |handle: &str| pms_tap::face_name(handle).as_deref() == Some(handle);
    if let Some(handle) = name.strip_suffix(".png").or_else(|| name.strip_suffix(".none")) {
        return ours(handle) && !favorites.iter().any(|f| f == handle);
    }
    let left = name.strip_suffix(".tmp").and_then(|rest| rest.rsplit_once('.')).and_then(|(rest, by)| Some((rest.strip_suffix(".png")?, by)));
    left.is_some_and(|(handle, by)| ours(handle) && !by.is_empty() && by.bytes().all(|b| b.is_ascii_digit()) && by.parse() != Ok(process))
}

/// Deletes what's in the pictures' folder for those who aren't `favorites` any more: files of exactly our naming (`stray`), in
/// exactly that folder, and nothing in any folder inside it. How many went.
fn tidy(favorites: &[String]) -> usize {
    let Ok(entries) = std::fs::read_dir(pms_tap::faces_dir()) else { return 0 };
    let gone = entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && e.file_name().to_str().is_some_and(|name| stray(name, favorites, std::process::id())));
    gone.filter(|e| std::fs::remove_file(e.path()).is_ok()).count()
}

/// What went wrong, for the log, without who it was about: no address (a channel's page is its name), and not the name.
fn quiet(why: &str, handle: &str) -> String {
    let words: Vec<&str> = why.split_whitespace().map(|word| if word.contains("://") || word.contains("twitch.tv") || word.contains("jtvnw.net") { "<an address>" } else { word }).collect();
    let said = words.join(" ");
    if said.to_ascii_lowercase().contains(handle) { "something that names them".into() } else { said }
}

/// Fetches `handle`'s picture and keeps it in `file`, and says in the log how that went, naming nobody.
fn fetch_one(handle: &str, file: &Path) -> Outcome {
    let kept = fetched(handle).and_then(|found| match found {
        Found::Nobody => Ok(None),
        Found::Picture(rgb, width, height) => {
            let (rgb, side) = fitted(&rgb, width, height, SIDE);
            let made = png(&rgb, side)?;
            save(file, &made).map_err(|e| format!("saving it: {e}"))?;
            Ok(Some(side))
        }
    });
    match kept {
        // How big it is each way, and no more: a file's size to the byte could be matched to whose picture it is.
        Ok(Some(side)) => {
            crate::log(format!("Twatch TV: a favorite's picture saved, {side} by {side}"));
            Outcome::Saved
        }
        Ok(None) => Outcome::Nobody,
        Err(e) => {
            crate::log(format!("Twatch TV: a favorite's picture couldn't be fetched ({}): it's tried again in {} hours at the soonest", quiet(&e, handle), RETRY.as_secs() / 3600));
            Outcome::Failed
        }
    }
}

fn run(shared: &Shared) {
    let started = Instant::now();
    let mut book = Book::default();
    let mut looked: Option<Instant> = None;
    let stopped = || shared.stop.load(Ordering::Relaxed);
    loop {
        // A second between looks at what there is to do, in steps short enough for a stop to be heard soon.
        for _ in 0..4 {
            if stopped() {
                return;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let at = Instant::now();
        let changed = shared.favorites.lock().ok().filter(|list| **list != book.favorites || book.changed.is_none()).map(|list| list.clone());
        if let Some(favorites) = changed {
            book.list(favorites, at);
            looked = None;
        }
        let Ok(_one) = ONE.lock() else { return };
        if looked.is_none_or(|l| at.duration_since(l) >= LOOK_AGAIN) {
            looked = Some(at);
            book.saved = book.favorites.iter().map(|h| pms_tap::face_file(h).and_then(|file| saved(&file))).collect();
        }
        if book.tidy_now(at) {
            let gone = tidy(&book.favorites);
            if gone > 0 {
                crate::log(format!("Twatch TV: {gone} files deleted from the favorites' pictures: those of channels that aren't favorites any more"));
            }
        }
        let Some(i) = book.next(started, SystemTime::now(), at) else { continue };
        let handle = book.favorites[i].clone();
        let Some(file) = pms_tap::face_file(&handle) else { continue };
        let outcome = fetch_one(&handle, &file);
        if book.done(&handle, outcome, SystemTime::now(), Instant::now()) {
            match note_none(&file) {
                Ok(()) => crate::log(format!("Twatch TV: a favorite has no picture to fetch (Twitch's page says nothing of a channel by that name): not asked again for {} days", STALE.as_secs() / 86400)),
                Err(e) => crate::log(format!("Twatch TV: a favorite has no picture to fetch, and that couldn't be noted ({e}): it's asked about again sooner")),
            }
        } else if outcome == Outcome::Nobody {
            crate::log(format!("Twatch TV: a favorite's page said nothing of its channel, as Twitch's does the first time in a while: asking once more in {} s", SECOND_LOOK.as_secs()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: &str = "https://static-cdn.jtvnw.net/jtv_user_pictures/e437c251-ced5-476f-b3c6-fd6686c51550-profile_image-300x300.png";

    #[test]
    fn a_pages_start_says_where_the_picture_is() {
        // As Twitch writes it, either way round, among the lines beside it; seen 2026-11-27.
        let page = format!(r#"<!DOCTYPE html><html><head><meta charset="utf-8"><title>crab - Twitch</title><meta property="og:title" content="crab - Twitch"/><meta property="og:image" content="{OWN}"/><meta property="og:type" content="video.other"/>"#);
        assert_eq!(address(&page), Some(OWN));
        let turned = format!(r#"<title>crab - Twitch</title><meta content="crab - Twitch" property="og:title"/><meta content="{OWN}" property="og:image"/><meta content="x" name="twitter:title"/>"#);
        assert_eq!(address(&turned), Some(OWN));
        // The page for nobody in particular: Twitch's own logo, which is an address, and not a channel's picture.
        let nobody = "<meta property='og:title' content='Twitch'><meta property='og:image' content='https://static-cdn.jtvnw.net/ttv-static-metadata/twitch_logo3.jpg'><meta property='og:type' content='website'>";
        assert_eq!(address(nobody), Some("https://static-cdn.jtvnw.net/ttv-static-metadata/twitch_logo3.jpg"));
        assert_eq!(address(nobody).and_then(sizes), None);
        // Cut off before the line ends, or without it, or with something that only looks like it.
        assert_eq!(address(&page[..page.find("-profile_image").unwrap()]), None, "half a line is no line");
        assert_eq!(address("<html><head><title>Twitch</title>"), None);
        assert_eq!(address(""), None);
        assert_eq!(address(r#"<meta name="og:image" content="x"/><meta data-property="og:image" content="y"/><metal property="og:image" content="z"/>"#), None);
        assert_eq!(address(r#"<meta property="og:image:width" content="300"/><meta property="og:image" content="first"/><meta property="og:image" content="second"/>"#), Some("first"));
    }

    #[test]
    fn only_twitchs_pictures_of_channels_are_asked_for() {
        let small = "https://static-cdn.jtvnw.net/jtv_user_pictures/e437c251-ced5-476f-b3c6-fd6686c51550-profile_image-70x70.png";
        assert_eq!(sizes(OWN), Some([small.to_string(), OWN.to_string()]), "the small one, then the one the page gave");
        // An older one, with hex before the size, and one Twitch gives a channel that has none of its own.
        let older = "https://static-cdn.jtvnw.net/jtv_user_pictures/crab-profile_image-9298dca608632101-300x300.jpeg";
        assert_eq!(sizes(older).map(|s| s[0].clone()).as_deref(), Some("https://static-cdn.jtvnw.net/jtv_user_pictures/crab-profile_image-9298dca608632101-70x70.jpeg"));
        let given = "https://static-cdn.jtvnw.net/user-default-pictures-uv/de130ab0-def7-11e9-b668-784f43822e80-profile_image-300x300.png";
        assert!(sizes(given).is_some_and(|s| s[0].ends_with("-profile_image-70x70.png") && s[0].starts_with("https://static-cdn.jtvnw.net/user-default-pictures-uv/")));
        for hostile in [
            "https://static-cdn.jtvnw.net/ttv-static-metadata/twitch_logo3.jpg",
            "http://static-cdn.jtvnw.net/jtv_user_pictures/a-profile_image-300x300.png",
            "https://static-cdn.jtvnw.net.example.com/jtv_user_pictures/a-profile_image-300x300.png",
            "https://example.com/jtv_user_pictures/a-profile_image-300x300.png",
            "https://static-cdn.jtvnw.net@example.com/jtv_user_pictures/a-profile_image-300x300.png",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/../previews-ttv/a-profile_image-300x300.png",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a/b-profile_image-300x300.png",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a-profile_image-300x300.png?x=1",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a-profile_image-300x300.png#x",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a b-profile_image-300x300.png",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a%2e%2e-profile_image-300x300.png",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a-profile_image-300x300.gif",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a-profile_image-300x300.png.exe",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a-profile_image-600x600.png",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a-profile_image-not_hex-300x300.png",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a-offline_image-300x300.png",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/-profile_image-300x300.png",
            "https://static-cdn.jtvnw.net/jtv_user_pictures/a-profile_image-300x300.png\n1 get 10 0 100 - https://example.com/",
            "",
        ] {
            assert_eq!(sizes(hostile), None, "{hostile}");
        }
        assert_eq!(sizes(&format!("https://static-cdn.jtvnw.net/jtv_user_pictures/{}-profile_image-300x300.png", "a".repeat(81))), None, "nor a name that goes on and on");
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// A book of `list`, none of them with a picture, as of `at`.
    fn book(list: &[&str], at: Instant) -> Book {
        let mut book = Book::default();
        book.list(names(list), at);
        book
    }

    #[test]
    fn those_with_no_picture_are_fetched_in_order_one_at_a_time_and_not_at_once() {
        let (started, now) = (Instant::now(), SystemTime::now());
        let s = Duration::from_secs;
        let mut book = book(&["a", "b", "c"], started);
        assert_eq!(book.next(started, now, started + s(19)), None, "nothing for the first 20 s");
        assert_eq!(book.next(started, now, started + FIRST), Some(0), "then the first in the list");
        assert!(!book.done("a", Outcome::Saved, now, started + s(21)));
        assert_eq!(book.next(started, now, started + s(25)), None, "not right after another");
        assert_eq!(book.next(started, now, started + s(26)), Some(1));
        book.done("b", Outcome::Saved, now, started + s(27));
        assert_eq!(book.next(started, now, started + s(40)), Some(2));
        book.done("c", Outcome::Saved, now, started + s(41));
        assert_eq!(book.next(started, now, started + s(4000)), None, "everybody has one: nothing to fetch");
        // One that can't have a file is never asked about.
        assert_eq!(self::book(&["con"], started).next(started, now, started + s(60)), None);
        assert_eq!(self::book(&["con", "crab"], started).next(started, now, started + s(60)), Some(1), "con is the console, to Windows");
    }

    #[test]
    fn a_picture_is_fetched_again_after_a_fortnight_the_oldest_first() {
        let (started, now) = (Instant::now(), SystemTime::now());
        let day = Duration::from_secs(24 * 60 * 60);
        let at = started + FIRST;
        let mut book = book(&["a", "b", "c", "d"], started);
        book.saved = vec![Some(now - day * 15), Some(now - day * 13), Some(now - day * 20), Some(now + day)];
        assert_eq!(book.next(started, now, at), Some(2), "the oldest of the stale");
        book.done("c", Outcome::Saved, now, at);
        assert_eq!(book.next(started, now, at + GAP), Some(0));
        book.done("a", Outcome::Saved, now, at + GAP);
        assert_eq!(book.next(started, now, at + GAP * 2), None, "13 days is young enough, and one from the future is as good as new");
        assert_eq!(book.next(started, now + day, at + GAP * 2), Some(1), "a day on, it's 14");
        // The note that somebody has none goes stale the same, and one with nothing at all comes before any of them.
        book.saved[3] = None;
        assert_eq!(book.next(started, now + day, at + GAP * 2), Some(3));
    }

    #[test]
    fn one_that_fails_waits_six_hours_and_failures_in_a_row_slow_it_all_down() {
        let (started, now) = (Instant::now(), SystemTime::now());
        let s = Duration::from_secs;
        let mut at = started + FIRST;
        let mut book = book(&["a", "b", "c"], started);
        assert!(!book.done("a", Outcome::Failed, now, at));
        assert_eq!(book.next(started, now, at + GAP), None, "a minute after a failure, not 5 s");
        assert_eq!(book.next(started, now, at + s(60)), Some(1), "and not the one that failed");
        at += s(60);
        book.done("b", Outcome::Failed, now, at);
        assert_eq!(book.next(started, now, at + s(119)), None, "two in a row: two minutes");
        at += s(120);
        assert_eq!(book.next(started, now, at), Some(2));
        book.done("c", Outcome::Saved, now, at);
        assert_eq!(book.next(started, now, at + GAP), None, "back to 5 s, and nobody left but those that failed");
        assert_eq!(book.next(started, now, started + FIRST + RETRY - s(1)), None);
        assert_eq!(book.next(started, now, started + FIRST + RETRY), Some(0), "six hours after it failed");
        // However many fail in a row, the wait's never more than an hour.
        assert_eq!([0, 1, 2, 3, 7, 40].map(gap), [GAP, s(60), s(120), s(240), MOST_GAP, MOST_GAP]);
        // A list written again forgets nobody who's still on it.
        book.list(names(&["c", "a"]), at);
        assert_eq!(book.next(started, now, at + s(60)), Some(0), "c's file hasn't been looked at since");
        assert!(book.failed.contains_key("a") && !book.failed.contains_key("b"));
    }

    #[test]
    fn a_page_that_says_nothing_is_asked_for_once_more_before_it_is_believed() {
        let (started, now) = (Instant::now(), SystemTime::now());
        let at = started + FIRST;
        let mut book = book(&["a", "b"], started);
        assert!(!book.done("a", Outcome::Nobody, now, at), "the first time, nothing's written down");
        assert_eq!(book.next(started, now, at + GAP), Some(1), "somebody else meanwhile");
        book.done("b", Outcome::Saved, now - Duration::from_secs(1), at + GAP);
        assert_eq!(book.next(started, now, at + SECOND_LOOK - Duration::from_secs(1)), None);
        assert_eq!(book.next(started, now, at + SECOND_LOOK), Some(0), "half a minute on, once more");
        // It has one after all (Twitch's page had only just been asked for).
        let mut found = Book { favorites: book.favorites.clone(), named: book.named.clone(), saved: book.saved.clone(), doubted: book.doubted.clone(), ..Book::default() };
        assert!(!found.done("a", Outcome::Saved, now, at + SECOND_LOOK));
        assert!(found.doubted.is_empty() && found.saved[0].is_some());
        // Or it says nothing again: there's nobody by that name, which is noted, and it's left alone until that's stale.
        assert!(book.done("a", Outcome::Nobody, now, at + SECOND_LOOK));
        assert_eq!(book.next(started, now, at + SECOND_LOOK * 10), None);
        assert_eq!(book.next(started, now + STALE, at + SECOND_LOOK * 10), Some(1), "b's was saved a moment before");
    }

    #[test]
    fn the_folder_is_tidied_once_the_list_has_settled() {
        let started = Instant::now();
        let mut book = book(&["a"], started);
        assert!(!book.tidy_now(started + SETTLED - Duration::from_secs(1)), "a list that's only just changed may change again");
        assert!(book.tidy_now(started + SETTLED));
        assert!(!book.tidy_now(started + SETTLED * 2), "once");
        book.list(names(&["a", "b"]), started + SETTLED * 3);
        assert!(!book.tidy_now(started + SETTLED * 3) && book.tidy_now(started + SETTLED * 4), "and once more when it changes");
    }

    #[test]
    fn only_our_own_files_for_those_off_the_list_are_deleted() {
        let favorites = names(&["crab", "lobster_9"]);
        // What's written for a favorite, by the names it's written under, is what's known for ours when the folder's tidied.
        let picture = pms_tap::face_file("shrimp").unwrap();
        let (none, tmp) = beside(&picture);
        for file in [&picture, &none, &tmp] {
            assert_eq!(file.parent(), Some(pms_tap::faces_dir().as_path()));
            assert!(stray(file.file_name().and_then(|n| n.to_str()).unwrap(), &favorites, std::process::id() + 1), "{}", file.display());
        }
        assert!(none.ends_with("shrimp.none") && tmp.to_string_lossy().ends_with(&format!("shrimp.png.{}.tmp", std::process::id())));
        for gone in ["shrimp.png", "shrimp.none", "shrimp.png.1234.tmp", "crab.png.1234.tmp", "old_one_.none"] {
            assert!(stray(gone, &favorites, 77), "{gone}");
        }
        for stays in [
            "crab.png", "crab.none", "lobster_9.png", "crab.png.77.tmp",
            // Not ours by their names: somebody's own files, a folder's worth of them.
            "Shrimp.png", "shrimp.PNG", "shrimp.jpg", "shrimp", "shrimp.png.bak", "shrimp.png.tmp", "shrimp.png.x1.tmp", "shrimp.none.1.tmp", "my shrimp.png", "shrimp-1.png", "sh.rimp.png", ".png", ".none", "con.png", "desktop.ini", "Thumbs.db",
            "shrimp.png:stream", r"..\shrimp.png", "sub/shrimp.png",
        ] {
            assert!(!stray(stays, &favorites, 77), "{stays}");
        }
        assert!(stray(&format!("{}.png", "a".repeat(25)), &favorites, 77) && !stray(&format!("{}.png", "a".repeat(26)), &favorites, 77));
    }

    #[test]
    fn a_picture_is_cut_square_and_made_small() {
        // Four by two, the left half red and the right half blue, with a green pixel at each end: its middle, two by two.
        let (r, g, b) = ([255u8, 0, 0], [0u8, 255, 0], [0u8, 0, 255]);
        let wide: Vec<u8> = [g, r, b, g, g, r, b, g].concat();
        assert_eq!(fitted(&wide, 4, 2, 70), ([r, b, r, b].concat(), 2), "small enough already: only cut square");
        // And as one pixel: the average of the four.
        assert_eq!(fitted(&wide, 4, 2, 1), (vec![128, 0, 128], 1));
        // 300 by 300 comes out 70 by 70, every pixel the average of the four or five each way it stands for.
        let big: Vec<u8> = (0..300 * 300).flat_map(|i| [(i % 300 * 255 / 299) as u8, (i / 300 * 255 / 299) as u8, 9]).collect();
        let (small, side) = fitted(&big, 300, 300, SIDE);
        assert_eq!((side, small.len()), (70, 70 * 70 * 3));
        assert!(small[0] < 4 && small[69 * 3] > 250 && small[69 * 70 * 3 + 1] > 250, "left to right and top to bottom, as it was");
        assert!(small.as_chunks::<3>().0.iter().all(|p| p[2] == 9));
        assert_eq!(fitted(&[1, 2, 3], 1, 1, SIDE), (vec![1, 2, 3], 1));
        // Tall: the middle rows.
        assert_eq!(fitted(&[g, r, g].concat(), 1, 3, SIDE), (r.to_vec(), 1));
    }

    #[test]
    fn the_file_that_is_kept_decodes_back_to_the_same_pixels() {
        let rgb: Vec<u8> = (0..SIDE * SIDE * 3).map(|i| (i * 7 % 256) as u8).collect();
        let file = png(&rgb, SIDE).unwrap();
        assert!(file.starts_with(b"\x89PNG\r\n\x1a\n"));
        let mut reader = png::Decoder::new(std::io::Cursor::new(&file)).read_info().unwrap();
        let mut back = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut back).unwrap();
        assert_eq!((info.width, info.height, info.color_type, info.bit_depth), (SIDE as u32, SIDE as u32, png::ColorType::Rgb, png::BitDepth::Eight));
        assert_eq!(back, rgb);
        // Pixels that aren't as many as the size says make no file.
        assert!(png(&rgb[1..], SIDE).is_err() && png(&[], 0).is_err() && png(&rgb, SIDE + 1).is_err());
    }

    #[test]
    fn the_log_never_says_who() {
        assert_eq!(quiet("its page: HTTP 503", "crab"), "its page: HTTP 503");
        assert_eq!(quiet("io: https://www.twitch.tv/crab: timed out", "crab"), "io: <an address> timed out");
        assert_eq!(quiet("www.twitch.tv/crab refused", "crab"), "<an address> refused");
        assert_eq!(quiet("no such host: Crab", "crab"), "something that names them");
    }
}
