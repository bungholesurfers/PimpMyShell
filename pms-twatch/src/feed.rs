//! A live MPEG-TS stream as a byte stream for Windows' Media Engine (engine.rs), which reads it with its own TS parser: bytes
//! in the order they came, a read waiting for what hasn't come yet. It can't be sought past, and has no length.
//!
//! What Windows' parser does with one: it reads in blocks of 256 KB, and after a read that gave it less it
//! goes on from where the next block would start, setting its position there, as if the rest of the block had been read;
//! and it goes back to the start once after its first look. Waiting for a whole block isn't to be done: a block is 10 s of
//! a 160p stream, more with its sound taken out, and the picture would start that late and stay that far behind. So where
//! it says it is counts for nothing but going back to the start: every read gets what comes next, as much as has come, to
//! the end of a TS packet (a segment is whole packets), and the block it thinks it skipped the rest of is never missed.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Media::MediaFoundation::{
    IMFAsyncCallback, IMFAsyncResult, IMFByteStream, IMFByteStream_Impl, MFBYTESTREAM_IS_READABLE, MFBYTESTREAM_SEEK_ORIGIN, MFCreateAsyncResult, MFInvokeCallback, msoBegin,
};
use windows_core::{BOOL, Error, HRESULT, IUnknown, Ref, implement};

/// How much that's been read is kept: Windows' parser goes back to the start once.
const KEEP_BEHIND: usize = 4 << 20;
/// A TS packet.
const PACKET: usize = 188;
/// How far back what's lately come is remembered (`longest_wait`).
const LATELY: Duration = Duration::from_secs(45);

#[derive(Default)]
pub(crate) struct Feed {
    inner: Mutex<Inner>,
    more: Condvar,
}

#[derive(Default)]
struct Inner {
    /// What's come, from `base` on.
    data: Vec<u8>,
    base: u64,
    /// Where the next read reads from.
    cursor: u64,
    ended: bool,
    /// Where each segment that's come ends, and how long it lasts, from the one that's being read on; and where that one
    /// starts: for how far behind the newest it's reading.
    segments: std::collections::VecDeque<(u64, f32)>,
    begun: u64,
    /// How many seconds of the stream have come in all.
    came: f32,
    /// When each segment came, as far back as `LATELY`, and the last before that.
    arrivals: std::collections::VecDeque<Instant>,
}

impl Feed {
    /// A segment that lasts `seconds`.
    pub(crate) fn push(&self, bytes: &[u8], seconds: f32) {
        if let Ok(mut i) = self.inner.lock() {
            i.data.extend_from_slice(bytes);
            let end = i.base + i.data.len() as u64;
            i.segments.push_back((end, seconds));
            i.came += seconds;
            let now = Instant::now();
            i.arrivals.push_back(now);
            while i.arrivals.get(1).is_some_and(|next| now.duration_since(*next) > LATELY) {
                i.arrivals.pop_front();
            }
        }
        self.more.notify_all();
    }

    /// The longest that nothing came for lately, up to now: what tells video that comes late from decoding that's slow.
    pub(crate) fn longest_wait(&self) -> Duration {
        let Ok(i) = self.inner.lock() else { return Duration::ZERO };
        let waits = i.arrivals.iter().zip(i.arrivals.iter().skip(1)).map(|(a, b)| b.duration_since(*a));
        waits.chain(i.arrivals.back().map(Instant::elapsed)).max().unwrap_or_default()
    }

    /// Nothing more will come: what's waiting gets what's left, and then the end.
    pub(crate) fn end(&self) {
        if let Ok(mut i) = self.inner.lock() {
            i.ended = true;
        }
        self.more.notify_all();
    }

    /// How many seconds of the stream have come in all.
    pub(crate) fn came(&self) -> f32 {
        self.inner.lock().map_or(0.0, |i| i.came)
    }

    /// How many seconds of what's come haven't been read yet, by its share of the segment that's being read: about how far
    /// behind the newest segment the picture is.
    pub(crate) fn ahead(&self) -> f32 {
        let Ok(mut i) = self.inner.lock() else { return 0.0 };
        let read_to = i.cursor;
        while let Some((end, _)) = i.segments.front().copied()
            && end <= read_to
        {
            i.begun = end;
            i.segments.pop_front();
        }
        let begun = i.begun;
        let reading = i.segments.front().map_or(0.0, |(end, s)| s * (end - read_to.max(begun)) as f32 / (end - begun).max(1) as f32);
        reading + i.segments.iter().skip(1).map(|(_, s)| s).sum::<f32>()
    }

    /// What comes next into `pb`, at most `cb` bytes, waiting for there to be some: how many. Fewer than asked for end with a
    /// whole packet, but for the stream's very last; none is the end.
    fn read(&self, pb: *mut u8, cb: u32) -> windows_core::Result<u32> {
        let mut i = self.inner.lock().map_err(|_| Error::from_hresult(HRESULT(0x8000_FFFF_u32 as i32)))?;
        let (from, n) = loop {
            let from = (i.cursor - i.base) as usize;
            let there = i.data.len() - from;
            let whole = if there >= cb as usize || i.ended { there.min(cb as usize) } else { there - ((i.cursor as usize + there) % PACKET).min(there) };
            if whole > 0 || i.ended {
                break (from, whole);
            }
            i = self.more.wait(i).map_err(|_| Error::from_hresult(HRESULT(0x8000_FFFF_u32 as i32)))?;
        };
        unsafe { std::ptr::copy_nonoverlapping(i.data.as_ptr().add(from), pb, n) };
        i.cursor += n as u64;
        // What's well behind is let go of.
        let behind = from + n;
        if behind > 2 * KEEP_BEHIND {
            let gone = behind - KEEP_BEHIND;
            i.data.drain(..gone);
            i.base += gone as u64;
        }
        Ok(n as u32)
    }

    /// Whether it's over and all of it's been read.
    pub(crate) fn read_out(&self) -> bool {
        self.inner.lock().is_ok_and(|i| i.ended && i.cursor >= i.base + i.data.len() as u64)
    }

    /// Back to the start, as Windows' parser goes once after its first look: whether what was there still is.
    fn rewind(&self) -> bool {
        self.inner.lock().is_ok_and(|mut i| {
            if i.base == 0 {
                i.cursor = 0;
            }
            i.base == 0
        })
    }
}

/// A read asked for: where to, how much, and the result to hand back with the callback.
struct Asked {
    pb: usize,
    cb: u32,
    result: IMFAsyncResult,
}

// The caller's buffer is its own until EndRead, and Media Foundation's objects may be used from any thread.
unsafe impl Send for Asked {}

/// The byte stream itself: reads in order, waiting; one thread does the waiting for every read asked for.
#[implement(IMFByteStream)]
pub(crate) struct Live {
    feed: Arc<Feed>,
    at: Arc<Mutex<u64>>,
    last: Arc<AtomicU32>,
    asks: Mutex<Sender<Asked>>,
}

impl Live {
    /// One reading `feed`.
    pub(crate) fn stream(feed: Arc<Feed>) -> IMFByteStream {
        let (at, last) = (Arc::new(Mutex::new(0u64)), Arc::new(AtomicU32::new(0)));
        let (tx, rx): (Sender<Asked>, Receiver<Asked>) = channel();
        let (reading, at_reader, last_reader) = (feed.clone(), at.clone(), last.clone());
        let _ = std::thread::Builder::new().name("twatch-feed".into()).spawn(move || {
            for asked in rx {
                let n = reading.read(asked.pb as *mut u8, asked.cb).unwrap_or(0);
                if let Ok(mut at) = at_reader.lock() {
                    *at += u64::from(n);
                }
                last_reader.store(n, Ordering::Release);
                let _ = unsafe { MFInvokeCallback(&asked.result) };
            }
        });
        Live { feed, at, last, asks: Mutex::new(tx) }.into()
    }
}

fn not_implemented() -> Error {
    Error::from_hresult(HRESULT(0x8000_4001_u32 as i32))
}

impl IMFByteStream_Impl for Live_Impl {
    fn GetCapabilities(&self) -> windows_core::Result<u32> {
        Ok(MFBYTESTREAM_IS_READABLE)
    }
    fn GetLength(&self) -> windows_core::Result<u64> {
        Ok(u64::MAX)
    }
    fn SetLength(&self, _: u64) -> windows_core::Result<()> {
        Err(not_implemented())
    }
    fn GetCurrentPosition(&self) -> windows_core::Result<u64> {
        Ok(self.at.lock().map_or(0, |a| *a))
    }
    fn SetCurrentPosition(&self, to: u64) -> windows_core::Result<()> {
        // Anywhere but the start is where it thinks the next block is: what comes next is what it gets there.
        if to == 0 && !self.feed.rewind() {
            return Err(Error::from_hresult(HRESULT(0x8007_0057_u32 as i32)));
        }
        if let Ok(mut at) = self.at.lock() {
            *at = to;
        }
        Ok(())
    }
    fn IsEndOfStream(&self) -> windows_core::Result<BOOL> {
        Ok(self.feed.read_out().into())
    }
    fn Read(&self, pb: *mut u8, cb: u32, read: *mut u32) -> windows_core::Result<()> {
        let n = self.feed.read(pb, cb)?;
        if let Ok(mut at) = self.at.lock() {
            *at += u64::from(n);
        }
        unsafe { *read = n };
        Ok(())
    }
    fn BeginRead(&self, pb: *mut u8, cb: u32, callback: Ref<IMFAsyncCallback>, state: Ref<IUnknown>) -> windows_core::Result<()> {
        let result = unsafe { MFCreateAsyncResult(None::<&IUnknown>, callback.as_ref(), state.as_ref())? };
        let sent = self.asks.lock().map_err(|_| Error::from_hresult(HRESULT(0x8000_FFFF_u32 as i32)))?.send(Asked { pb: pb as usize, cb, result });
        sent.map_err(|_| Error::from_hresult(HRESULT(0x8000_FFFF_u32 as i32)))
    }
    fn EndRead(&self, _: Ref<IMFAsyncResult>) -> windows_core::Result<u32> {
        Ok(self.last.load(Ordering::Acquire))
    }
    fn Write(&self, _: *const u8, _: u32) -> windows_core::Result<u32> {
        Err(not_implemented())
    }
    fn BeginWrite(&self, _: *const u8, _: u32, _: Ref<IMFAsyncCallback>, _: Ref<IUnknown>) -> windows_core::Result<()> {
        Err(not_implemented())
    }
    fn EndWrite(&self, _: Ref<IMFAsyncResult>) -> windows_core::Result<u32> {
        Err(not_implemented())
    }
    fn Seek(&self, origin: MFBYTESTREAM_SEEK_ORIGIN, offset: i64, _: u32) -> windows_core::Result<u64> {
        let mut at = self.at.lock().map_err(|_| Error::from_hresult(HRESULT(0x8000_FFFF_u32 as i32)))?;
        let to = if origin == msoBegin { offset } else { *at as i64 + offset };
        if to < 0 || (to == 0 && !self.feed.rewind()) {
            return Err(Error::from_hresult(HRESULT(0x8007_0057_u32 as i32)));
        }
        *at = to as u64;
        Ok(*at)
    }
    fn Flush(&self) -> windows_core::Result<()> {
        Ok(())
    }
    fn Close(&self) -> windows_core::Result<()> {
        self.feed.end();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(feed: &Feed, cb: usize) -> Vec<u8> {
        let mut buf = vec![0u8; cb];
        let n = feed.read(buf.as_mut_ptr(), cb as u32).unwrap() as usize;
        buf.truncate(n);
        buf
    }

    #[test]
    fn a_read_gets_what_has_come_in_whole_packets_and_waits_only_for_some() {
        let feed = Arc::new(Feed::default());
        // A segment of two packets and a bit: a block's worth is asked for, and what's there comes, to the end of a packet.
        feed.push(&[1; 2 * PACKET + 10], 2.0);
        assert_eq!(read(&feed, 262_144).len(), 2 * PACKET);
        assert!(feed.ahead() > 0.0 && feed.ahead() < 0.1, "all but the end of the segment's read: {}", feed.ahead());
        // With less than a packet there, it waits for the rest of it.
        let reader = feed.clone();
        let waiting = std::thread::spawn(move || read(&reader, 262_144));
        std::thread::sleep(std::time::Duration::from_millis(50));
        feed.push(&[2; PACKET - 10], 2.0);
        assert_eq!(waiting.join().unwrap(), [vec![1u8; 10], vec![2u8; PACKET - 10]].concat());
        assert_eq!(feed.ahead(), 0.0);
        // No more than was asked for, wherever that ends; and at the end, what's left, then nothing.
        feed.push(&[3; 3 * PACKET], 2.0);
        assert_eq!(read(&feed, 200).len(), 200);
        feed.push(&[4; 5], 2.0);
        feed.end();
        assert_eq!(read(&feed, 262_144).len(), 3 * PACKET - 200 + 5, "the stream's last bytes, a whole packet or not");
        assert_eq!(read(&feed, 262_144).len(), 0);
        // Back to the start, once, as Windows' parser goes.
        assert!(feed.rewind());
        assert_eq!(read(&feed, 4), [1; 4]);
    }

    #[test]
    fn the_longest_wait_is_the_longest_between_two_or_since_the_last() {
        let feed = Feed::default();
        assert_eq!(feed.longest_wait(), Duration::ZERO);
        let now = Instant::now();
        let ago = |ms| now.checked_sub(Duration::from_millis(ms)).unwrap();
        feed.inner.lock().unwrap().arrivals.extend([ago(9000), ago(8000), ago(3000), ago(2000)]);
        assert_eq!(feed.longest_wait(), Duration::from_secs(5));
        feed.inner.lock().unwrap().arrivals.truncate(2);
        assert!(feed.longest_wait() >= Duration::from_secs(8), "nothing since");
    }

    #[test]
    fn a_long_segment_partly_read_counts_only_for_what_is_left_of_it() {
        let feed = Feed::default();
        for _ in 0..3 {
            feed.push(&[1; 10 * PACKET], 4.0);
        }
        assert_eq!(feed.ahead(), 12.0);
        read(&feed, 5 * PACKET);
        assert_eq!(feed.ahead(), 10.0);
        read(&feed, 10 * PACKET);
        assert_eq!(feed.ahead(), 6.0, "half of the second, and the third");
        read(&feed, 15 * PACKET);
        assert_eq!(feed.ahead(), 0.0);
    }

    #[test]
    fn whats_long_read_is_let_go() {
        let big = Arc::new(Feed::default());
        big.push(&vec![7u8; 3 * KEEP_BEHIND], 2.0);
        assert_eq!(read(&big, 3 * KEEP_BEHIND).len(), 3 * KEEP_BEHIND);
        assert!(!big.rewind(), "the start's gone");
        big.push(&[9; PACKET], 2.0);
        assert_eq!(read(&big, 1), [9], "and it reads on from where it was");
    }
}
