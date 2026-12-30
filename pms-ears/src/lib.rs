//! What pms-ears.exe hears of what the PC plays, as figures: how loud it is, band by band, its kicks and its snaps, and its beat. They go on
//! a board (`Board`), a small piece of memory shared with whoever draws by them (the TVs' studio), which looks at it once a frame: nobody's
//! woken by it, and nothing waits. No sound is ever on it, or kept anywhere: not a sample leaves the listener, only what's in `Figures`.
//!
//! `hear` is the analysis, which is fed samples and knows nothing of where they come from; main.rs listens.

pub mod hear;

use std::sync::atomic::{AtomicU32, Ordering, fence};

use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

/// How many bands, from the lowest bass to the hiss.
pub const BANDS: usize = 20;

/// The beat: every how many seconds, when one of them was (`now`'s seconds), which one that was since the beat was found, and how sure of it
/// (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Beat {
    pub period: f64,
    pub at: f64,
    pub count: u32,
    pub sure: f32,
}

/// What's heard, as of a moment.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Figures {
    /// When (`now`'s seconds): 0 where nothing's been heard yet.
    pub at: f64,
    /// How loud it is, against how loud it's been lately: 0 to 1.
    pub loud: f32,
    /// Each band the same way, the lowest first.
    pub bands: [f32; BANDS],
    /// The kicks so far, when the last one was, and how hard (about 1 to 6).
    pub kicks: u32,
    pub kick_at: f64,
    pub kick: f32,
    /// The snares and claps so far.
    pub snaps: u32,
    pub beat: Option<Beat>,
}

impl Figures {
    /// How far into the beat `at` is, 0 to 1, and which beat it is; none, where there's no beat to speak of.
    pub fn beat_at(&self, at: f64) -> Option<(u32, f32)> {
        let b = self.beat.filter(|b| b.period > 0.0 && b.sure >= SURE)?;
        let since = (at - b.at) / b.period;
        let whole = since.floor();
        Some((b.count.wrapping_add_signed(whole.clamp(-1e6, 1e6) as i32), (since - whole) as f32))
    }

    /// Whether anything's been heard within the last second of `at`.
    pub fn hearing(&self, at: f64) -> bool {
        self.loud > 0.0 && (at - self.at).abs() < 1.0
    }
}

/// A beat this sure is one to dance to: below it, it's speech, or music without one.
pub const SURE: f32 = 0.12;

/// Seconds, by the clock every process on the PC shares.
pub fn now() -> f64 {
    let (mut count, mut per_second) = (0i64, 0i64);
    // Neither fails since Windows XP.
    unsafe {
        let _ = QueryPerformanceCounter(&mut count);
        let _ = QueryPerformanceFrequency(&mut per_second);
    }
    count as f64 / per_second.max(1) as f64
}

/// How many words a board has: its turn, and the figures'.
const WORDS: usize = 16 + BANDS;
const BYTES: usize = WORDS * 4;

/// The memory the figures go on. One writes; any number read.
pub struct Board {
    words: *const AtomicU32,
    mapping: HANDLE,
}

// Every word's an atomic, and the mapping's lasts as long as this.
unsafe impl Send for Board {}
unsafe impl Sync for Board {}

impl Board {
    /// A new one, with nothing on it.
    pub fn make() -> Result<Board, String> {
        let mapping = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, BYTES as u32, None) }.map_err(|e| format!("the board: {e}"))?;
        Board::of(mapping)
    }

    /// The one that `handle`'s this process's handle to, which is this one's from now on.
    pub fn from_handle(handle: usize) -> Result<Board, String> {
        Board::of(HANDLE(handle as _))
    }

    fn of(mapping: HANDLE) -> Result<Board, String> {
        let view = unsafe { MapViewOfFile(mapping, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, BYTES) };
        if view.Value.is_null() {
            let e = windows::core::Error::from_thread();
            unsafe {
                let _ = CloseHandle(mapping);
            }
            return Err(format!("the board: {e}"));
        }
        Ok(Board { words: view.Value as *const AtomicU32, mapping })
    }

    /// Its handle, for handing to another process.
    pub fn handle(&self) -> usize {
        self.mapping.0 as usize
    }

    fn words(&self) -> &[AtomicU32] {
        unsafe { std::slice::from_raw_parts(self.words, WORDS) }
    }

    /// Puts `f` on it. Only the listener does.
    pub fn write(&self, f: &Figures) {
        let words = self.words();
        let turn = words[0].load(Ordering::Relaxed);
        // Odd while it's being written, so that nobody takes half of one and half of another.
        words[0].store(turn.wrapping_add(1) | 1, Ordering::Relaxed);
        fence(Ordering::Release);
        for (word, v) in words[1..].iter().zip(packed(f)) {
            word.store(v, Ordering::Relaxed);
        }
        words[0].store((turn.wrapping_add(1) | 1).wrapping_add(1), Ordering::Release);
    }

    /// What's on it now. Nothing, if the listener was in the middle of writing every time it was looked at.
    pub fn read(&self) -> Option<Figures> {
        let words = self.words();
        for _ in 0..16 {
            let turn = words[0].load(Ordering::Acquire);
            if turn & 1 == 0 {
                let took: [u32; WORDS - 1] = std::array::from_fn(|i| words[i + 1].load(Ordering::Relaxed));
                fence(Ordering::Acquire);
                if words[0].load(Ordering::Relaxed) == turn {
                    return Some(unpacked(&took));
                }
            }
            std::hint::spin_loop();
        }
        None
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.words as *mut _ });
            let _ = CloseHandle(self.mapping);
        }
    }
}

fn packed(f: &Figures) -> [u32; WORDS - 1] {
    let two = |v: f64| [v.to_bits() as u32, (v.to_bits() >> 32) as u32];
    let beat = f.beat.unwrap_or_default();
    let ([a, b], [c, d], [e, g]) = (two(f.at), two(f.kick_at), two(beat.at));
    let mut words = [0; WORDS - 1];
    words[..15].copy_from_slice(&[a, b, f.loud.to_bits(), f.kicks, c, d, f.kick.to_bits(), f.snaps, u32::from(f.beat.is_some()), e, g, (beat.period as f32).to_bits(), beat.count, beat.sure.to_bits(), 0]);
    for (word, v) in words[15..].iter_mut().zip(f.bands) {
        *word = v.to_bits();
    }
    words
}

/// What `packed` packed. Whatever's on the board, each figure's one that can be drawn by: the listener's in a sandbox, and what it writes
/// isn't taken on trust.
fn unpacked(w: &[u32; WORDS - 1]) -> Figures {
    // A time's no more than the PC's been on for: thirty thousand years will do.
    let two = |i: usize| Some(f64::from_bits(u64::from(w[i]) | u64::from(w[i + 1]) << 32)).filter(|v| v.abs() < 1e12).unwrap_or(0.0);
    let one = |i: usize, most: f32| Some(f32::from_bits(w[i])).filter(|v| v.is_finite()).unwrap_or(0.0).clamp(0.0, most);
    let period = f64::from(one(11, 10.0));
    Figures {
        at: two(0),
        loud: one(2, 1.0),
        kicks: w[3],
        kick_at: two(4),
        kick: one(6, 10.0),
        snaps: w[7],
        beat: (w[8] == 1 && period > 0.1).then(|| Beat { period, at: two(9), count: w[12], sure: one(13, 1.0) }),
        bands: std::array::from_fn(|i| one(15 + i, 1.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> Figures {
        Figures {
            at: 1234.5,
            loud: 0.5,
            bands: std::array::from_fn(|i| i as f32 / BANDS as f32),
            kicks: 7,
            kick_at: 1234.25,
            kick: 2.5,
            snaps: 3,
            beat: Some(Beat { period: 0.5, at: 1234.0, count: 40, sure: 0.75 }),
        }
    }

    #[test]
    fn whats_put_on_the_board_is_whats_read() {
        let board = Board::make().unwrap();
        assert_eq!(board.read(), Some(Figures::default()));
        for f in [some(), Figures { beat: None, ..some() }, Figures::default()] {
            board.write(&f);
            assert_eq!(board.read(), Some(f));
        }
    }

    /// Whatever a listener that's been taken over writes, what's read is a figure in its range.
    #[test]
    fn nonsense_on_the_board_is_still_figures() {
        for v in [f32::NAN.to_bits(), f32::INFINITY.to_bits(), (-5f32).to_bits(), u32::MAX, 0x7fef_ffff] {
            let mut w = [v; WORDS - 1];
            w[8] = 1;
            let f = unpacked(&w);
            assert!(f.at.is_finite() && f.kick_at.is_finite() && (0.0..=1.0).contains(&f.loud) && f.bands.iter().all(|b| (0.0..=1.0).contains(b)));
            assert!(f.beat.is_none_or(|b| b.at.is_finite() && b.period > 0.1 && b.period <= 10.0));
            if let Some((_, far)) = f.beat_at(1000.0) {
                assert!((0.0..=1.0).contains(&far));
            }
        }
    }

    #[test]
    fn the_beat_goes_on_from_where_it_was_heard() {
        let f = some();
        assert_eq!(f.beat_at(1234.0), Some((40, 0.0)));
        let (n, far) = f.beat_at(1235.75).unwrap();
        assert!(n == 43 && (far - 0.5).abs() < 1e-6);
        assert_eq!(f.beat_at(1233.75).unwrap().0, 39);
        assert_eq!(Figures { beat: Some(Beat { sure: 0.01, ..f.beat.unwrap() }), ..f }.beat_at(1234.0), None);
        assert!(f.hearing(1234.9) && !f.hearing(1240.0));
    }

    /// Two threads, one writing and one reading as fast as they can: never half of one and half of another.
    #[test]
    fn nobody_reads_half_a_turn() {
        let board = Board::make().unwrap();
        std::thread::scope(|s| {
            s.spawn(|| {
                for i in 0..200_000u32 {
                    let v = (i % 1000) as f32 / 1000.0;
                    board.write(&Figures { at: f64::from(i), loud: v, bands: [v; BANDS], kicks: i, ..Default::default() });
                }
            });
            for _ in 0..200_000 {
                if let Some(f) = board.read() {
                    let v = (f.kicks % 1000) as f32 / 1000.0;
                    assert!(f.at == f64::from(f.kicks) && f.loud == v && f.bands == [v; BANDS], "{f:?}");
                }
            }
        });
    }
}
