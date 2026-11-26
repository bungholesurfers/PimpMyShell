//! A live MPEG-TS stream as a byte stream for Windows' Media Engine (engine.rs), which reads it with its own TS parser: bytes
//! in the order they came, a read waiting for what hasn't come yet. It can't be sought past, and has no length.
//!
//! What Windows' parser does with one (2026-11-26): it reads in blocks and takes a short read to mean a whole block was
//! read, going on from the next one and skipping the rest, so a read waits for all it asked for (or the end); it sets its
//! position ahead of what's come, where the next read waits; and it goes back to the start once after its first look.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};

use windows::Win32::Media::MediaFoundation::{
    IMFAsyncCallback, IMFAsyncResult, IMFByteStream, IMFByteStream_Impl, MFBYTESTREAM_IS_READABLE, MFBYTESTREAM_SEEK_ORIGIN, MFCreateAsyncResult, MFInvokeCallback, msoBegin,
};
use windows_core::{BOOL, Error, HRESULT, IUnknown, Ref, implement};

/// How much that's been read is kept: Windows' parser goes back to the start once.
const KEEP_BEHIND: usize = 4 << 20;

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
    /// Where it was last read up to.
    read_to: u64,
    ended: bool,
    /// Where each segment that's come ends, and how long it lasts: for how far behind the newest it's reading.
    segments: std::collections::VecDeque<(u64, f32)>,
}

impl Feed {
    /// A segment that lasts `seconds`.
    pub(crate) fn push(&self, bytes: &[u8], seconds: f32) {
        if let Ok(mut i) = self.inner.lock() {
            i.data.extend_from_slice(bytes);
            let end = i.base + i.data.len() as u64;
            i.segments.push_back((end, seconds));
        }
        self.more.notify_all();
    }

    /// Nothing more will come: what's waiting gets what's left, and then the end.
    pub(crate) fn end(&self) {
        if let Ok(mut i) = self.inner.lock() {
            i.ended = true;
        }
        self.more.notify_all();
    }

    /// How many seconds of what's come haven't been read yet: about how far behind the newest segment the picture is.
    pub(crate) fn ahead(&self) -> f32 {
        let Ok(mut i) = self.inner.lock() else { return 0.0 };
        let read_to = i.read_to;
        while i.segments.front().is_some_and(|(end, _)| *end <= read_to) {
            i.segments.pop_front();
        }
        i.segments.iter().map(|(_, s)| s).sum()
    }

    /// `cb` bytes from `at` into `pb`, waiting for them: how many (fewer only at the end). Gone before what's kept, an error.
    fn read(&self, at: u64, pb: *mut u8, cb: u32) -> windows_core::Result<u32> {
        let mut i = self.inner.lock().map_err(|_| Error::from_hresult(HRESULT(0x8000_FFFF_u32 as i32)))?;
        while i.base + (i.data.len() as u64) < at + u64::from(cb) && !i.ended {
            i = self.more.wait(i).map_err(|_| Error::from_hresult(HRESULT(0x8000_FFFF_u32 as i32)))?;
        }
        if at < i.base {
            return Err(Error::from_hresult(HRESULT(0x8007_0057_u32 as i32)));
        }
        let from = (at - i.base) as usize;
        let n = i.data.len().saturating_sub(from).min(cb as usize);
        unsafe { std::ptr::copy_nonoverlapping(i.data.as_ptr().add(from), pb, n) };
        i.read_to = at + n as u64;
        // What's well behind is let go of.
        let behind = from + n;
        if behind > 2 * KEEP_BEHIND {
            let gone = behind - KEEP_BEHIND;
            i.data.drain(..gone);
            i.base += gone as u64;
        }
        Ok(n as u32)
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
                let n = at_reader.lock().map_or(0, |mut at| {
                    let n = reading.read(*at, asked.pb as *mut u8, asked.cb).unwrap_or(0);
                    *at += u64::from(n);
                    n
                });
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
        // Ahead of what's come is where the next read waits for it.
        if let Ok(mut at) = self.at.lock() {
            *at = to;
        }
        Ok(())
    }
    fn IsEndOfStream(&self) -> windows_core::Result<BOOL> {
        let at = self.at.lock().map_or(0, |a| *a);
        Ok(self.feed.inner.lock().is_ok_and(|i| i.ended && at >= i.base + i.data.len() as u64).into())
    }
    fn Read(&self, pb: *mut u8, cb: u32, read: *mut u32) -> windows_core::Result<()> {
        let mut at = self.at.lock().map_err(|_| Error::from_hresult(HRESULT(0x8000_FFFF_u32 as i32)))?;
        let n = self.feed.read(*at, pb, cb)?;
        *at += u64::from(n);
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
        if to < 0 {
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

    #[test]
    fn a_read_waits_for_all_it_asked_for_and_whats_read_is_let_go() {
        let feed = Arc::new(Feed::default());
        let mut buf = vec![0u8; 8];
        feed.push(&[1, 2, 3], 2.0);
        let reader = feed.clone();
        let waiting = std::thread::spawn(move || {
            let mut buf = vec![0u8; 5];
            let n = reader.read(0, buf.as_mut_ptr(), 5).unwrap();
            (n, buf)
        });
        std::thread::sleep(std::time::Duration::from_millis(50));
        feed.push(&[4, 5, 6], 2.0);
        assert_eq!(waiting.join().unwrap(), (5, vec![1, 2, 3, 4, 5]), "it waited for the fourth and fifth");
        assert_eq!(feed.ahead(), 2.0, "the second segment's not all read");
        feed.end();
        assert_eq!(feed.read(5, buf.as_mut_ptr(), 8).unwrap(), 1, "at the end, what's left");
        assert_eq!(feed.read(6, buf.as_mut_ptr(), 8).unwrap(), 0);

        let big = Arc::new(Feed::default());
        big.push(&vec![7u8; 3 * KEEP_BEHIND], 2.0);
        let mut chunk = vec![0u8; 3 * KEEP_BEHIND];
        assert_eq!(big.read(0, chunk.as_mut_ptr(), (3 * KEEP_BEHIND) as u32).unwrap() as usize, 3 * KEEP_BEHIND);
        assert!(big.read(0, chunk.as_mut_ptr(), 1).is_err(), "what was well behind is gone");
        big.push(&[9], 2.0);
        assert_eq!(big.read((3 * KEEP_BEHIND) as u64, chunk.as_mut_ptr(), 1).unwrap(), 1);
        assert_eq!(chunk[0], 9);
    }
}
