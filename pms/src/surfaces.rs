//! The TVs' pictures, handed on to a helper that shows them: Twaterama (twatch/rama.rs), and the Media Pimper's window (pimper.rs).
//! A picture's a DirectComposition surface, which its process presents to and offers by its handle there; the daemon takes a copy
//! of the handle, sees that it's what it should be, and hands it over. The helper never opens another process, nor could it from
//! its sandbox.

use std::collections::HashMap;
use std::os::windows::io::RawHandle;

/// A process that pictures are handed over from, opened to take handles out of it.
struct Source(windows::Win32::Foundation::HANDLE);

impl Drop for Source {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// What kind of kernel object a DirectComposition surface's handle is, as Windows 11 names it (as the TAP's screen.rs has it).
const SURFACE_KIND: &str = "DxgkCompositionObject";

/// What kind of kernel object `handle` (the daemon's) is, as Windows names it.
fn kind_of(handle: usize) -> String {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryObject(handle: *mut core::ffi::c_void, class: u32, info: *mut core::ffi::c_void, length: u32, returned: *mut u32) -> i32;
    }
    const OBJECT_TYPE_INFORMATION: u32 = 2;
    // PUBLIC_OBJECT_TYPE_INFORMATION: its name (a UNICODE_STRING: its length in bytes, then a pointer to the name, which is in the
    // same buffer) and more after.
    let mut info = [0u64; 128];
    let mut returned = 0;
    if unsafe { NtQueryObject(handle as *mut _, OBJECT_TYPE_INFORMATION, info.as_mut_ptr().cast(), size_of_val(&info) as u32, &mut returned) } < 0 {
        return "?".into();
    }
    let length = (info[0] & 0xFFFF) as usize / 2;
    let (name, start) = (info[1] as usize, info.as_ptr() as usize);
    if name < start || name + length * 2 > start + size_of_val(&info) || length > 64 {
        return "?".into();
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(name as *const u16, length) })
}

/// Hands the helper `to` is `mine`, the daemon's own copy of what's to be a DirectComposition surface's handle, and closes it here
/// whatever comes of that: what it's called there. A handle to anything else isn't handed over.
pub(crate) fn surface_to(mine: usize, to: RawHandle) -> Result<usize, String> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    let kind = kind_of(mine);
    let handed = if kind == SURFACE_KIND { pms_spawn::hand_to(to, mine) } else { Err(format!("its handle isn't a surface but a {kind}")) };
    let _ = unsafe { CloseHandle(HANDLE(mine as *mut _)) };
    handed
}

/// Whether `process` is the studio's: pms-studio.exe, beside the daemon's own program, started by the daemon.
fn studio(process: windows::Win32::Foundation::HANDLE) -> bool {
    use windows::Win32::System::Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW};
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryInformationProcess(process: *mut core::ffi::c_void, class: i32, to: *mut core::ffi::c_void, room: u32, filled: *mut u32) -> i32;
    }
    const BASIC_INFORMATION: i32 = 0;
    // PROCESS_BASIC_INFORMATION, six words, the last of which is the process that started it.
    let mut basic = [0usize; 6];
    if unsafe { NtQueryInformationProcess(process.0, BASIC_INFORMATION, basic.as_mut_ptr().cast(), size_of_val(&basic) as u32, std::ptr::null_mut()) } != 0 || basic[5] != std::process::id() as usize {
        return false;
    }
    let (mut image, mut len) = ([0u16; 1024], 1024u32);
    if unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(image.as_mut_ptr()), &mut len) }.is_err() {
        return false;
    }
    std::env::current_exe().is_ok_and(|ours| String::from_utf16_lossy(&image[..len as usize]).eq_ignore_ascii_case(&ours.with_file_name("pms-studio.exe").to_string_lossy()))
}

/// What hands the TV sets' pictures to a helper, and the processes they've come from (the studio's), by their ids.
#[derive(Default)]
pub(crate) struct Passer {
    sources: HashMap<u32, Source>,
}

impl Passer {
    /// Hands over `handle`, which is process `from`'s, to the helper `to` is: what it's called there. Whose a TV set's pictures are
    /// is what its screen says, which the studio writes, and the studio's sandboxed for being what might not tell the truth: they're
    /// taken only from the daemon itself (the TVs drawn here) or the studio, and only a DirectComposition surface's.
    pub(crate) fn pass(&mut self, from: u32, handle: u64, to: RawHandle) -> Result<usize, String> {
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE, PROCESS_QUERY_LIMITED_INFORMATION};
        let source = if from == std::process::id() {
            unsafe { GetCurrentProcess() }
        } else {
            // A new studio: the one before it has ended, and isn't held on to.
            if !self.sources.contains_key(&from) {
                self.sources.clear();
            }
            match self.sources.entry(from) {
                std::collections::hash_map::Entry::Occupied(o) => o.get().0,
                std::collections::hash_map::Entry::Vacant(v) => {
                    let process = Source(unsafe { OpenProcess(PROCESS_DUP_HANDLE | PROCESS_QUERY_LIMITED_INFORMATION, false, from) }.map_err(|e| format!("pid {from}: {e}"))?);
                    if !studio(process.0) {
                        return Err(format!("pid {from} is neither the daemon nor its studio"));
                    }
                    v.insert(process).0
                }
            }
        };
        let mine = pms_spawn::pass(source.0, handle as usize, unsafe { GetCurrentProcess() }.0)?;
        surface_to(mine, to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_surface_s_handle_is_handed_over_and_only_from_the_studio_or_the_daemon() {
        use windows::Win32::System::Threading::{CreateEventW, GetCurrentProcess};
        let event = unsafe { CreateEventW(None, false, false, None) }.expect("an event");
        assert_eq!(kind_of(event.0 as usize), "Event");
        assert!(surface_to(event.0 as usize, unsafe { GetCurrentProcess() }.0).is_err_and(|e| e.contains("Event")), "closed here all the same");
        assert!(!studio(unsafe { GetCurrentProcess() }), "the tests' own program is no studio, nor started by itself");
    }
}
