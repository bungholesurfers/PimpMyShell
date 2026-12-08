//! What goes between the console and the game it's playing, which is a process of its own (so that the console's still
//! there, and its window with it, when the game ends): the game's pictures one way, in memory they share, and what's done
//! at the window the other, down a pipe. Any game the console plays speaks this, whatever it's written in: POOM through
//! this, ROCK in C of its own. All of it is written down for a game's side in pms-pimpbox/LINK.md.

//!
//! Nothing here is the engine's: the console takes this, and none of the engine with it, which would want what only the game
//! gives it. What's the engine's to say (the picture's size, its keys' numbers) is written out here, and the game checks
//! that it's what the engine says, as it's built.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_ALL_ACCESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile};
use windows_core::PCWSTR;

/// The size of POOM's picture, which is the engine's; and the most of any game's, whatever its shape: no picture has more
/// pixels than this.
pub const ACROSS: usize = 640;
pub const DOWN: usize = 400;

/// The keys, by the engine's numbers for them (its doomkeys): those the console's window sends. Letters and digits are their
/// own small letters and digits.
pub mod keys {
    pub const RIGHTARROW: u8 = 0xae;
    pub const LEFTARROW: u8 = 0xac;
    pub const UPARROW: u8 = 0xad;
    pub const DOWNARROW: u8 = 0xaf;
    pub const STRAFE_L: u8 = 0xa0;
    pub const STRAFE_R: u8 = 0xa1;
    pub const USE: u8 = 0xa2;
    pub const FIRE: u8 = 0xa3;
    pub const ESCAPE: u8 = 27;
    pub const ENTER: u8 = 13;
    pub const TAB: u8 = 9;
    pub const BACKSPACE: u8 = 0x7f;
    pub const PAUSE: u8 = 0xff;
    pub const EQUALS: u8 = b'=';
    pub const MINUS: u8 = b'-';
    pub const RSHIFT: u8 = 0x80 + 0x36;
    pub const LALT: u8 = 0x80 + 0x38;
    /// F1 to F12.
    pub const F: [u8; 12] = [0xbb, 0xbc, 0xbd, 0xbe, 0xbf, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xd7, 0xd8];
}

/// What a slot holds, in bytes: a picture of `ACROSS` by `DOWN`, or a smaller one of any shape.
const PICTURE: usize = ACROSS * DOWN * 4;
const PICTURES_AT: usize = 64;
/// Two, so that the newest is never the one being drawn over.
const BYTES: usize = PICTURES_AT + 2 * PICTURE;
/// What the header says it is, at 8: that each slot says its picture's size, at 16 and on. (A game from before there were
/// sizes wrote none, and its pictures are `ACROSS` by `DOWN`.)
const VERSION: u32 = 1;
const VERSION_AT: usize = 8;
/// How big a slot is, in bytes, at 12: for a game to see how big a picture may be.
const SLOT_BYTES_AT: usize = 12;
/// Each slot's picture's size, across and down, two u32s a slot: 0 by 0 is `ACROSS` by `DOWN`.
const SIZES_AT: usize = 16;

/// The game's pictures, seen from either side.
pub struct Pictures {
    mapping: HANDLE,
    view: *mut u8,
}

impl Pictures {
    /// Pictures with no name, which nothing can open but by the handle the game is given: the console makes them, and says in
    /// their header what they are.
    pub fn unnamed() -> Result<Pictures, String> {
        let mapping = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, BYTES as u32, PCWSTR::null()) }.map_err(|e| format!("the game's pictures: {e}"))?;
        let pictures = Pictures::mapped(mapping)?;
        pictures.word(VERSION_AT).store(VERSION, Ordering::Relaxed);
        pictures.word(SLOT_BYTES_AT).store(PICTURE as u32, Ordering::Relaxed);
        Ok(pictures)
    }

    /// The pictures whose handle this process was given: the game takes them up.
    pub fn from_handle(handle: usize) -> Result<Pictures, String> {
        Pictures::mapped(HANDLE(handle as *mut _))
    }

    /// The handle to hand the game.
    pub fn handle(&self) -> usize {
        self.mapping.0 as usize
    }

    fn mapped(mapping: HANDLE) -> Result<Pictures, String> {
        let view = unsafe { MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, BYTES) };
        if view.Value.is_null() {
            let _ = unsafe { CloseHandle(mapping) };
            return Err("the game's pictures: couldn't map them".into());
        }
        Ok(Pictures { mapping, view: view.Value.cast() })
    }

    /// How many pictures have been put up.
    fn count(&self) -> &AtomicU64 {
        unsafe { &*self.view.cast::<AtomicU64>() }
    }

    /// A u32 of the header, at `at`.
    fn word(&self, at: usize) -> &AtomicU32 {
        unsafe { &*self.view.add(at).cast::<AtomicU32>() }
    }

    fn slot(&self, n: u64) -> *mut u8 {
        unsafe { self.view.add(PICTURES_AT + (n % 2) as usize * PICTURE) }
    }

    /// The size of the picture in picture `n`'s slot, as the game said it: None for one that couldn't be (no length to one of
    /// its sides, or more than a slot holds). One that says nothing is `ACROSS` by `DOWN`.
    fn size(&self, n: u64) -> Option<(usize, usize)> {
        let at = SIZES_AT + (n % 2) as usize * 8;
        let (across, down) = (self.word(at).load(Ordering::Relaxed) as usize, self.word(at + 4).load(Ordering::Relaxed) as usize);
        match (across, down) {
            (0, 0) => Some((ACROSS, DOWN)),
            _ => (across >= 1 && down >= 1 && across.saturating_mul(down) <= ACROSS * DOWN).then_some((across, down)),
        }
    }

    /// Puts up a picture: `ACROSS` by `DOWN` pixels.
    pub fn put(&self, pixels: &[u32]) {
        self.put_sized(pixels, (ACROSS, DOWN));
    }

    /// Puts up a picture of `across` by `down` pixels, no more than `ACROSS` times `DOWN` of them: its pixels, then its size,
    /// then the count, which says it's there.
    pub fn put_sized(&self, pixels: &[u32], (across, down): (usize, usize)) {
        assert!(pixels.len() == across * down && across * down <= ACROSS * DOWN && across > 0);
        let next = self.count().load(Ordering::Relaxed) + 1;
        unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr().cast::<u8>(), self.slot(next), pixels.len() * 4) };
        let at = SIZES_AT + (next % 2) as usize * 8;
        self.word(at).store(across as u32, Ordering::Relaxed);
        self.word(at + 4).store(down as u32, Ordering::Relaxed);
        self.count().store(next, Ordering::Release);
    }

    /// None put up, and no sizes said: for before a game starts, with the one before it gone, so that what that one left isn't
    /// taken for the new one's.
    pub fn clear(&self) {
        self.count().store(0, Ordering::Release);
        for at in (SIZES_AT..SIZES_AT + 16).step_by(4) {
            self.word(at).store(0, Ordering::Relaxed);
        }
    }

    /// The newest picture into `out`, if it's newer than `after`: which it is, and its size.
    pub fn newest(&self, after: u64, out: &mut Vec<u32>) -> Option<(u64, (usize, usize))> {
        let mut taken = None;
        // With two slots, the one this picture's in is drawn over by the picture after next, which the game begins once the
        // next is up. If the next is up by the time this has copied, `out` may be part one picture and part another: so it
        // looks again, and takes the newer. A few goes, and after those what it has, which is no worse than not looking.
        for _ in 0..3 {
            let n = self.count().load(Ordering::Acquire);
            if n == after || n == 0 {
                break;
            }
            // One whose size can't be is skipped, as if it weren't there.
            let Some((across, down)) = self.size(n) else { break };
            out.resize(across * down, 0);
            unsafe { std::ptr::copy_nonoverlapping(self.slot(n), out.as_mut_ptr().cast::<u8>(), across * down * 4) };
            taken = Some((n, (across, down)));
            if self.count().load(Ordering::Acquire) == n {
                break;
            }
        }
        taken
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(windows::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS { Value: self.view.cast() });
            let _ = CloseHandle(self.mapping);
        }
    }
}

/// What the console tells the game.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Said {
    /// A key, by the game's own number for it, going down or coming up.
    Key { down: bool, key: u8 },
    /// The mouse: which buttons are down, and how far it's gone across since it last said.
    Mouse { buttons: i32, across: i32 },
    /// The window's been opened, or closed: closing it pauses a game in progress, and opening it carries on.
    Opened,
    Closed,
    /// Nobody's watching, or somebody is again: with nobody watching the game stands still.
    Rest,
    Wake,
}

impl Said {
    /// As it goes down the pipe: eight bytes.
    pub fn pack(self) -> [u8; 8] {
        let (kind, a, x) = match self {
            Said::Key { down, key } => (1, u8::from(down), i32::from(key)),
            Said::Mouse { buttons, across } => (2, buttons as u8, across),
            Said::Opened => (3, 0, 0),
            Said::Closed => (4, 0, 0),
            Said::Rest => (5, 0, 0),
            Said::Wake => (6, 0, 0),
        };
        let x = x.to_le_bytes();
        [kind, a, 0, 0, x[0], x[1], x[2], x[3]]
    }

    pub fn unpack(b: [u8; 8]) -> Option<Said> {
        let x = i32::from_le_bytes([b[4], b[5], b[6], b[7]]);
        Some(match b[0] {
            1 => Said::Key { down: b[1] != 0, key: x as u8 },
            2 => Said::Mouse { buttons: i32::from(b[1]), across: x },
            3 => Said::Opened,
            4 => Said::Closed,
            5 => Said::Rest,
            6 => Said::Wake,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_arrives_as_it_was_said() {
        for said in [Said::Key { down: true, key: 173 }, Said::Key { down: false, key: 27 }, Said::Mouse { buttons: 5, across: -1234 }, Said::Opened, Said::Closed, Said::Rest, Said::Wake] {
            assert_eq!(Said::unpack(said.pack()), Some(said));
        }
        assert_eq!(Said::unpack([0; 8]), None);
    }

    #[test]
    fn the_newest_picture_is_the_one_seen() {
        // As the game gets them: a copy of the console's handle, which it then owns.
        let console = Pictures::unnamed().unwrap();
        let game = {
            use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle};
            use windows::Win32::System::Threading::GetCurrentProcess;
            let mut copy = HANDLE::default();
            unsafe { DuplicateHandle(GetCurrentProcess(), HANDLE(console.handle() as *mut _), GetCurrentProcess(), &mut copy, 0, false, DUPLICATE_SAME_ACCESS) }.unwrap();
            Pictures::from_handle(copy.0 as usize).unwrap()
        };
        let mut seen = Vec::new();
        assert_eq!(console.newest(0, &mut seen), None, "none yet");
        game.put(&vec![7; ACROSS * DOWN]);
        game.put(&vec![9; ACROSS * DOWN]);
        assert_eq!(console.newest(0, &mut seen), Some((2, (ACROSS, DOWN))));
        assert!(seen.iter().all(|p| *p == 9));
        assert_eq!(console.newest(2, &mut seen), None, "and none newer");
    }

    /// The header as a game written in another language reads and writes it (pimpbox-games-interface.md): its version and slot
    /// size at 8 and 12, each slot's size at 16 on, a picture of any shape in a slot, rows packed; and a game that says no size
    /// (POOM before there were sizes) still means 640 by 400.
    #[test]
    fn a_picture_says_its_size_and_one_that_says_none_is_pooms() {
        let console = Pictures::unnamed().unwrap();
        let bytes = |at: usize, n: usize| unsafe { std::slice::from_raw_parts(console.view.add(at), n).to_vec() };
        assert_eq!(bytes(8, 8), [1, 0, 0, 0, 0x00, 0xA0, 0x0F, 0x00], "version 1, and 1,024,000 bytes a slot");
        let mut seen = Vec::new();
        // As a game in C puts one up: the pixels, the size, the count.
        let small: Vec<u32> = (0..320 * 200).map(|i| i as u32).collect();
        unsafe {
            std::ptr::copy_nonoverlapping(small.as_ptr().cast::<u8>(), console.view.add(PICTURES_AT + PICTURE), small.len() * 4);
            console.view.add(24).cast::<[u32; 2]>().write([320, 200]);
        }
        console.count().store(1, Ordering::Release);
        assert_eq!(console.newest(0, &mut seen), Some((1, (320, 200))));
        assert_eq!(seen, small);
        // A size that can't be is no picture.
        for size in [[641, 400], [0, 400], [1, 0], [u32::MAX, u32::MAX], [256_001, 1]] {
            unsafe { console.view.add(16).cast::<[u32; 2]>().write(size) };
            console.count().store(2, Ordering::Release);
            assert_eq!(console.newest(1, &mut seen), None, "{size:?}");
        }
        // Cleared for the next game, and then one that says nothing is POOM's size.
        console.clear();
        assert_eq!(console.newest(0, &mut seen), None);
        assert_eq!(bytes(16, 16), [0; 16]);
        console.count().store(1, Ordering::Release);
        assert_eq!(console.newest(0, &mut seen), Some((1, (ACROSS, DOWN))));
        // And POOM's own say so now.
        console.put_sized(&vec![3; 100 * 50], (100, 50));
        console.put(&vec![4; ACROSS * DOWN]);
        assert_eq!(bytes(16, 16), [100, 0, 0, 0, 50, 0, 0, 0, 0x80, 2, 0, 0, 0x90, 1, 0, 0], "slot 0's, then slot 1's");
        assert_eq!(console.newest(2, &mut seen), Some((3, (ACROSS, DOWN))));
        assert!(seen.iter().all(|p| *p == 4));
    }
}
