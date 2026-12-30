//! This process's ends of its helpers' pipes. What a helper says is read a line at a time, each only so long (`next_line`). What
//! it's told waits its turn for a thread that writes it (`Mouth`), so that one that's stopped reading, its pipe full, holds up
//! nothing here, and is found out (`Mouth::stuck`). And what it asks for is under way only so many times at once (`Few`), and what
//! it says that goes on (to the log, a file, a window) goes on only so often (`Quota`), and only so long (`clipped`).

use std::fs::File;
use std::io::{BufRead, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The longest line a helper says, in bytes: what they say is short. One that's longer is skipped; one that goes on past `ENDLESS`
/// with no end is the last that's listened to.
const LONGEST: usize = 4096;
const ENDLESS: usize = 1 << 20;

/// The next line it says (without its end), up to `LONGEST` bytes: `Some(None)` for one that's longer, skipped; None once it's
/// said no more, or once a line's gone on past `ENDLESS`.
pub(crate) fn next_line(from: &mut impl BufRead) -> Option<Option<String>> {
    let mut line = Vec::new();
    from.by_ref().take(LONGEST as u64 + 1).read_until(b'\n', &mut line).ok()?;
    if line.is_empty() {
        return None;
    }
    if line.len() <= LONGEST || line.ends_with(b"\n") {
        while line.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
            line.pop();
        }
        return Some(Some(String::from_utf8_lossy(&line).into_owned()));
    }
    // Too long: the rest of it's read and let go of, as far as its end.
    let mut skipped = line.len();
    loop {
        let read = from.fill_buf().ok()?;
        if read.is_empty() {
            return None;
        }
        let (n, ended) = read.iter().position(|b| *b == b'\n').map_or((read.len(), false), |at| (at + 1, true));
        from.consume(n);
        if ended {
            return Some(None);
        }
        skipped += n;
        if skipped > ENDLESS {
            return None;
        }
    }
}

/// How many things may wait to be told to a helper that isn't reading (as it starts, it's told of dozens before it's looked), and
/// how long one may take to go down its pipe before it's taken to have stopped reading for good: one that's well reads them as
/// they come.
const WAITING: usize = 1024;
const STUCK: Duration = Duration::from_secs(10);

/// What a helper's told on: its stdin, written by a thread of its own. The pipe closes once this and its copies are gone and what
/// was waiting has been written; or at once, as the helper ends.
#[derive(Clone)]
pub(crate) struct Mouth {
    queue: SyncSender<Vec<u8>>,
    /// Since when what's being written has been.
    writing: Arc<Mutex<Option<Instant>>>,
}

impl Mouth {
    /// `who`: what the thread's called.
    pub(crate) fn new(to: File, who: &str) -> Result<Mouth, String> {
        let (queue, said) = sync_channel::<Vec<u8>>(WAITING);
        let writing: Arc<Mutex<Option<Instant>>> = Arc::default();
        let since = writing.clone();
        let write = move |mut to: File| {
            while let Ok(what) = said.recv() {
                *since.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
                let written = to.write_all(&what).and_then(|()| to.flush());
                *since.lock().unwrap_or_else(PoisonError::into_inner) = None;
                if written.is_err() {
                    break;
                }
            }
        };
        std::thread::Builder::new().name(format!("to {who}")).spawn(move || write(to)).map_err(|e| format!("{who}: what it's told on: {e}"))?;
        Ok(Mouth { queue, writing })
    }

    /// Says `what`, without waiting: whether there was anybody to say it to, and room.
    pub(crate) fn say(&self, what: impl Into<Vec<u8>>) -> bool {
        self.queue.try_send(what.into()).is_ok()
    }

    /// Says `what`, waiting for room if there's none: for a thread that has nothing else to do. Whether there was anybody to say it
    /// to: there isn't once the helper's ended.
    pub(crate) fn say_in_turn(&self, what: Vec<u8>) -> bool {
        match self.queue.try_send(what) {
            Ok(()) => true,
            Err(TrySendError::Full(what)) => self.queue.send(what).is_ok(),
            Err(TrySendError::Disconnected(_)) => false,
        }
    }

    /// Whether it's stopped reading, by all appearances: to be ended, and started again.
    pub(crate) fn stuck(&self) -> bool {
        self.writing.lock().unwrap_or_else(PoisonError::into_inner).is_some_and(|since| since.elapsed() > STUCK)
    }
}

/// How many of what a helper asks for may be under way at once.
#[derive(Clone)]
pub(crate) struct Few {
    most: usize,
    now: Arc<AtomicUsize>,
}

/// One of them, for as long as it's held.
pub(crate) struct One(Arc<AtomicUsize>);

impl Few {
    pub(crate) fn new(most: usize) -> Few {
        Few { most, now: Arc::default() }
    }

    /// Another one, unless there are as many as there may be.
    pub(crate) fn another(&self) -> Option<One> {
        self.now.try_update(Ordering::AcqRel, Ordering::Acquire, |n| (n < self.most).then_some(n + 1)).ok()?;
        Some(One(self.now.clone()))
    }
}

impl Drop for One {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// How many of something a helper may say in a while: far more than one that's well ever does. What's over isn't heard, and the log
/// has that once, however much there is of it.
pub(crate) struct Quota {
    /// Who says what, for the log.
    what: &'static str,
    most: u32,
    per: Duration,
    /// When the while being counted began, and how many there have been in it.
    since: Option<Instant>,
    had: u32,
    logged: bool,
}

impl Quota {
    pub(crate) const fn new(what: &'static str, most: u32, per: Duration) -> Quota {
        Quota { what, most, per, since: None, had: 0, logged: false }
    }

    /// Whether there's room for another, now.
    pub(crate) fn another(&mut self) -> bool {
        self.another_at(Instant::now())
    }

    fn another_at(&mut self, now: Instant) -> bool {
        if self.since.is_none_or(|since| now.saturating_duration_since(since) >= self.per) {
            (self.since, self.had) = (Some(now), 0);
        }
        if self.had < self.most {
            self.had += 1;
            return true;
        }
        if !std::mem::replace(&mut self.logged, true) {
            crate::log(format!("{}: more than {} in {} s; what's over that isn't heard, now or later", self.what, self.most, self.per.as_secs()));
        }
        false
    }
}

/// What a helper said, for the log or for somebody to read: one line, of `most` characters at most.
pub(crate) fn clipped(said: &str, most: usize) -> String {
    said.chars().take(most).map(|c| if c.is_control() { ' ' } else { c }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::{FromRawHandle, OwnedHandle};

    #[test]
    fn a_line_too_long_is_skipped_and_one_that_never_ends_is_the_last() {
        let said = format!("focus 3\r\n{}\nview grid\nclosing", "x".repeat(LONGEST + 10));
        let mut from = std::io::BufReader::new(said.as_bytes());
        assert_eq!(next_line(&mut from), Some(Some("focus 3".into())));
        assert_eq!(next_line(&mut from), Some(None), "too long");
        assert_eq!(next_line(&mut from), Some(Some("view grid".into())));
        assert_eq!(next_line(&mut from), Some(Some("closing".into())));
        assert_eq!(next_line(&mut from), None);
        assert_eq!(next_line(&mut std::io::BufReader::new(std::io::repeat(b'y'))), None, "never ends");
    }

    fn pipe() -> (File, File) {
        use windows::Win32::Foundation::HANDLE;
        let (mut read, mut write) = (HANDLE::default(), HANDLE::default());
        unsafe { windows::Win32::System::Pipes::CreatePipe(&mut read, &mut write, None, 0) }.unwrap();
        let file = |h: HANDLE| File::from(unsafe { OwnedHandle::from_raw_handle(h.0) });
        (file(read), file(write))
    }

    #[test]
    fn a_helper_that_isnt_reading_holds_nobody_up() {
        let (mut read, write) = pipe();
        let mouth = Mouth::new(write, "a test").unwrap();
        // More than the pipe holds, then as much as waits: said at once, until there's no more room.
        let began = Instant::now();
        let mut said = 0;
        while mouth.say(vec![b'x'; 1000]) {
            said += 1;
            assert!(said < 10_000, "it never fills");
        }
        assert!(said >= WAITING && began.elapsed() < Duration::from_secs(5), "{said} in {:?}", began.elapsed());
        // One that reads again hears all of it, and the end.
        drop(mouth);
        let mut heard = Vec::new();
        read.read_to_end(&mut heard).unwrap();
        assert_eq!(heard.len(), said * 1000);
        // Nobody there: nothing's said.
        let (read, write) = pipe();
        let mouth = Mouth::new(write, "a test").unwrap();
        drop(read);
        while mouth.say(*b"anybody?") {
            std::thread::sleep(Duration::from_millis(1));
            assert!(began.elapsed() < Duration::from_secs(30));
        }
        assert!(!mouth.say_in_turn(b"no".to_vec()) && !mouth.stuck());
    }

    #[test]
    fn only_so_many_at_once() {
        let few = Few::new(2);
        let (one, _two) = (few.another().unwrap(), few.another().unwrap());
        assert!(few.another().is_none());
        drop(one);
        assert!(few.another().is_some());
    }

    #[test]
    fn only_so_many_in_a_while() {
        let (mut quota, began) = (Quota::new("a test: what it said", 3, Duration::from_secs(60)), Instant::now());
        let at = |s: u64| began + Duration::from_secs(s);
        assert!((0..3).all(|s| quota.another_at(at(s))));
        assert!(!quota.another_at(at(4)) && !quota.another_at(at(59)) && quota.logged);
        // The next while starts afresh.
        assert!((60..63).all(|s| quota.another_at(at(s))) && !quota.another_at(at(63)));
    }

    #[test]
    fn whats_said_is_one_line_and_only_so_long() {
        assert_eq!(clipped("a game\r\n2026-01-01 the daemon's own\u{1b}[2J", 100), "a game  2026-01-01 the daemon's own [2J");
        assert_eq!(clipped(&"é".repeat(500), 100), "é".repeat(100));
    }
}
