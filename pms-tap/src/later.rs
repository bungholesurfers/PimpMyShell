//! Work for later, on two threads kept for the TAP's life, rather than a thread started for each wait.
//!
//! Every thread a process starts can cost it for good: NVIDIA's user-mode graphics driver, which Explorer has loaded to draw the
//! taskbar, keeps 184 bytes of Explorer's heap for each one and never frees them when the thread ends (2026-11-29: 500 threads
//! that did nothing left 500 such blocks, each pointing into the driver). Explorer runs for days, and the TAP used to start a
//! thread to wait on for every tooltip, remote, glow and notification picture. So waits are queued here instead: `after` runs a
//! job once its time has come, `every` runs one again and again until it says to stop, all of them on one thread, in the order
//! they're due, and quickly (a wait, then a hop to the UI thread, mostly). Pictures, which take longer to read and scale (more
//! on a slow drive), have a thread of their own (`picture`), so that no wait waits on one.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

type Job = Box<dyn FnOnce() + Send>;

/// One worker thread and what's waiting for it: when each job is due, the order it was asked for in (for jobs due at the same
/// moment), and the job. Its thread's started with the first job; one that couldn't be is tried again with the next.
struct Worker {
    name: &'static str,
    queue: Mutex<Vec<(Instant, u64, Job)>>,
    wake: Condvar,
    /// Its thread's running; and held while it's being started, so that it's started once.
    running: AtomicBool,
    starting: Mutex<()>,
    asked: AtomicU64,
}

impl Worker {
    const fn new(name: &'static str) -> Worker {
        Worker { name, queue: Mutex::new(Vec::new()), wake: Condvar::new(), running: AtomicBool::new(false), starting: Mutex::new(()), asked: AtomicU64::new(0) }
    }

    fn after(&'static self, delay: Duration, job: Job) -> bool {
        self.queued(delay, job, || std::thread::Builder::new().name(self.name.into()).spawn(move || self.work()).map(drop))
    }

    /// `after`, with `spawn` to start its thread if it isn't running. Without one, the job isn't taken: it's let go of, and it
    /// says so (false), for whoever asked to let go of what's waiting for it (a latch that says a wait's on).
    fn queued(&'static self, delay: Duration, job: Job, spawn: impl FnOnce() -> std::io::Result<()>) -> bool {
        if !self.running.load(Ordering::Acquire) {
            let _starting = crate::lock(&self.starting);
            if !self.running.load(Ordering::Acquire) {
                if let Err(e) = spawn() {
                    crate::log(format!("later: no thread for {}: {e}", self.name));
                    return false;
                }
                self.running.store(true, Ordering::Release);
            }
        }
        let order = self.asked.fetch_add(1, Ordering::Relaxed);
        crate::lock(&self.queue).push((Instant::now() + delay, order, job));
        self.wake.notify_one();
        true
    }

    /// The next job that's due, run, and so on; asleep until one is.
    fn work(&self) {
        loop {
            let job = {
                let mut queue = crate::lock(&self.queue);
                loop {
                    let now = Instant::now();
                    let next = queue.iter().enumerate().min_by_key(|(_, (due, order, _))| (*due, *order)).map(|(i, (due, _, _))| (i, *due));
                    match next {
                        Some((i, due)) if due <= now => break queue.remove(i).2,
                        Some((_, due)) => queue = self.wake.wait_timeout(queue, due - now).unwrap_or_else(|e| e.into_inner()).0,
                        None => queue = self.wake.wait(queue).unwrap_or_else(|e| e.into_inner()),
                    }
                }
            };
            // One that panics takes nothing else with it.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
        }
    }
}

/// The waits: quick jobs, mostly a hop to the UI thread once their time's come.
static WAITS: Worker = Worker::new("pms-later");
/// Pictures read and scaled for notification cards: a big one, or one on a slow drive, holds up only the next picture.
static PICTURES: Worker = Worker::new("pms-pictures");

/// Runs `job` on the TAP's worker for waits once `delay` has passed. It should be quick: the other waits wait for it. Whether
/// it's to run: not without a thread to run it on (the next job tries again for one), and then whatever's waiting for it, a
/// latch that says a wait's on, is the caller's to let go of.
pub(crate) fn after(delay: Duration, job: impl FnOnce() + Send + 'static) -> bool {
    WAITS.after(delay, Box::new(job))
}

/// Runs `step` every `period`, the first time `period` from now, for as long as it says to go on (true).
pub(crate) fn every(period: Duration, step: impl Fn() -> bool + Send + Sync + 'static) {
    fn again(period: Duration, step: Arc<dyn Fn() -> bool + Send + Sync>) {
        after(period, move || {
            if step() {
                again(period, step);
            }
        });
    }
    again(period, Arc::new(step));
}

/// Runs `job`, which reads or scales a picture, on the TAP's worker for pictures, after those before it. Whether it's to run, as
/// `after` says.
pub(crate) fn picture(job: impl FnOnce() + Send + 'static) -> bool {
    PICTURES.after(Duration::ZERO, Box::new(job))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn jobs_run_in_the_order_theyre_due_on_one_thread() {
        let (tx, rx) = mpsc::channel();
        for (name, ms) in [("third", 120u64), ("first", 20), ("second", 60), ("also first", 20)] {
            let tx = tx.clone();
            after(Duration::from_millis(ms), move || tx.send((name, std::thread::current().id())).unwrap());
        }
        let got: Vec<_> = (0..4).map(|_| rx.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), ["first", "also first", "second", "third"]);
        assert!(got.iter().all(|g| g.1 == got[0].1), "all on the one worker");
        assert_ne!(got[0].1, std::thread::current().id());
    }

    #[test]
    fn every_goes_on_until_told_to_stop() {
        let (tx, rx) = mpsc::channel();
        let n = std::sync::atomic::AtomicU32::new(0);
        let tx = Mutex::new(tx);
        every(Duration::from_millis(10), move || {
            let i = n.fetch_add(1, Ordering::Relaxed) + 1;
            crate::lock(&tx).send(i).unwrap();
            i < 3
        });
        let got: Vec<u32> = (0..3).map(|_| rx.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
        assert_eq!(got, [1, 2, 3]);
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err(), "and stops when told");
    }

    /// A worker whose thread couldn't be started doesn't take the job (it says so, and lets go of it), and tries again with the
    /// next; once it's running, it isn't started again.
    #[test]
    fn a_thread_that_couldnt_be_started_is_tried_again_with_the_next_job() {
        static TRIED: Worker = Worker::new("pms-later-test");
        let (tx, rx) = mpsc::channel::<&str>();
        let first = tx.clone();
        assert!(!TRIED.queued(Duration::ZERO, Box::new(move || first.send("first").unwrap()), || Err(std::io::Error::other("no threads to be had"))));
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err(), "let go of");
        let second = tx.clone();
        assert!(TRIED.after(Duration::ZERO, Box::new(move || second.send("second").unwrap())));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok("second"));
        assert!(TRIED.queued(Duration::ZERO, Box::new(move || tx.send("third").unwrap()), || panic!("started again")));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok("third"));
    }
}
