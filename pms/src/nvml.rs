//! NVIDIA GPUs' performance states (P0 the busiest, up to P12 or so at rest), from NVML - the management library
//! NVIDIA's driver installs (nvml.dll) - loaded if it's there; nothing without it. Other makers' GPUs have no such
//! library worth the name, so they show no state.

use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::sync::{Arc, Mutex, Weak};

use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_core::{HSTRING, PCSTR};

type Device = *mut c_void;
type Init = unsafe extern "C" fn() -> i32;
type Shutdown = unsafe extern "C" fn() -> i32;
type Count = unsafe extern "C" fn(*mut u32) -> i32;
type ByIndex = unsafe extern "C" fn(u32, *mut Device) -> i32;
type Name = unsafe extern "C" fn(Device, *mut c_char, u32) -> i32;
type PState = unsafe extern "C" fn(Device, *mut u32) -> i32;

pub struct Nvml {
    lib: HMODULE,
    /// Set once `nvmlInit` has gone through: each is undone by an `nvmlShutdown`.
    shutdown: Option<Shutdown>,
    pstate: Option<PState>,
    /// The GPUs, by name.
    devices: Vec<(String, Device)>,
}

// NVML's handles are good on any thread.
unsafe impl Send for Nvml {}
unsafe impl Sync for Nvml {}

/// The one that's open, while a sampler has it: a new sampler (each change to the meters makes one) takes the same, rather than
/// loading and starting NVML again, which takes a moment; and the last to let go shuts it down and frees the library.
static OPEN: Mutex<Weak<Nvml>> = Mutex::new(Weak::new());

impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            if let Some(shutdown) = self.shutdown {
                shutdown();
            }
            let _ = FreeLibrary(self.lib);
        }
    }
}

impl Nvml {
    /// NVML, if NVIDIA's driver is installed and it starts: the one that's open already, if there is one.
    pub fn shared() -> Option<Arc<Nvml>> {
        let mut open = OPEN.lock().ok()?;
        if let Some(nvml) = open.upgrade() {
            return Some(nvml);
        }
        let nvml = Arc::new(Nvml::open()?);
        *open = Arc::downgrade(&nvml);
        Some(nvml)
    }

    fn open() -> Option<Nvml> {
        let lib = ["nvml.dll", r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll"]
            .iter()
            .find_map(|p| unsafe { LoadLibraryW(&HSTRING::from(*p)) }.ok())?;
        // From here on, Drop frees the library, and shuts NVML down once it's started, whichever way this returns.
        let mut nvml = Nvml { lib, shutdown: None, pstate: None, devices: Vec::new() };
        let get = |name: &str| unsafe { GetProcAddress(lib, PCSTR(format!("{name}\0").as_ptr())) };
        unsafe {
            let init: Init = std::mem::transmute(get("nvmlInit_v2")?);
            let shutdown: Shutdown = std::mem::transmute(get("nvmlShutdown")?);
            let count: Count = std::mem::transmute(get("nvmlDeviceGetCount_v2")?);
            let by_index: ByIndex = std::mem::transmute(get("nvmlDeviceGetHandleByIndex_v2")?);
            let name: Name = std::mem::transmute(get("nvmlDeviceGetName")?);
            let pstate: PState = std::mem::transmute(get("nvmlDeviceGetPerformanceState")?);
            nvml.pstate = Some(pstate);
            if init() != 0 {
                return None;
            }
            nvml.shutdown = Some(shutdown);
            let mut n = 0u32;
            if count(&mut n) != 0 {
                return None;
            }
            for i in 0..n {
                let mut d: Device = std::ptr::null_mut();
                if by_index(i, &mut d) != 0 {
                    continue;
                }
                let mut buf = [0 as c_char; 96];
                if name(d, buf.as_mut_ptr(), buf.len() as u32) != 0 {
                    continue;
                }
                let s = std::ffi::CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned();
                nvml.devices.push((s, d));
            }
        }
        Some(nvml)
    }

    /// Each GPU's performance state ("P8"), by adapter name (as DXGI names it: NVML's names are the same). Two
    /// GPUs of one name come in NVML's order.
    pub fn states(&self) -> HashMap<String, Vec<String>> {
        let mut out: HashMap<String, Vec<String>> = HashMap::new();
        let Some(pstate) = self.pstate else { return out };
        for (name, d) in &self.devices {
            let mut p = 32u32;
            let state = if unsafe { pstate(*d, &mut p) } == 0 && p < 32 { format!("P{p}") } else { String::new() };
            out.entry(name.clone()).or_default().push(state);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_core::w;

    /// Two samplers at once share one NVML, and once neither has it, it's shut down: before, each new sampler started it
    /// again and nothing ever stopped it. (nvmlInit pins its library, seen 2026-11-25: it stays loaded whatever's freed, so
    /// what's checked is that NVML says it isn't started.) Says nothing on a PC without NVIDIA's driver.
    #[test]
    fn nvml_is_shared_and_shut_down() {
        let Some(a) = super::Nvml::shared() else { return };
        let b = super::Nvml::shared().unwrap();
        assert!(std::sync::Arc::ptr_eq(&a, &b));
        let (pstate, device) = (a.pstate.unwrap(), a.devices.first().map(|d| d.1));
        drop((a, b));
        // 1: NVML_ERROR_UNINITIALIZED. Only asked while the library's still there, as it is once pinned.
        if let Some(d) = device
            && unsafe { GetModuleHandleW(w!("nvml.dll")) }.is_ok()
        {
            let mut p = 0u32;
            assert_eq!(unsafe { pstate(d, &mut p) }, 1);
        }
        // And it starts again after.
        let again = super::Nvml::shared().unwrap();
        assert!(device.is_none() || !again.devices.is_empty());
    }
}
