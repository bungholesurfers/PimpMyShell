//! What NVIDIA's driver says of its card while NOVIDEO's window shows it racing: its performance state, its clocks, how busy it
//! is, its power and its temperature. Through NVML: `nvml.dll`, which NVIDIA's driver puts in Windows' own folder, loaded from
//! there and nowhere else. Read a couple of times a second while the race is on; nothing at all on a PC without it.

use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{s, w};

/// NVML's answer to each call: 0, it's answered.
type Ret = i32;
type Device = *mut std::ffi::c_void;

#[repr(C)]
#[derive(Default)]
struct Utilization {
    gpu: u32,
    memory: u32,
}

/// The calls it's asked, as NVML has them (`nvml.h`), by the kinds they are.
type Init = unsafe extern "C" fn() -> Ret;
type Count = unsafe extern "C" fn(*mut u32) -> Ret;
type ByIndex = unsafe extern "C" fn(u32, *mut Device) -> Ret;
type Name = unsafe extern "C" fn(Device, *mut u8, u32) -> Ret;
type OfKind = unsafe extern "C" fn(Device, u32, *mut u32) -> Ret;
type Busy = unsafe extern "C" fn(Device, *mut Utilization) -> Ret;
type One = unsafe extern "C" fn(Device, *mut u32) -> Ret;

struct Api {
    count: Count,
    by_index: ByIndex,
    name: Name,
    clock: OfKind,
    utilization: Busy,
    pstate: One,
    power: One,
    temperature: OfKind,
}

/// The driver, asked about one card.
pub struct Nvml {
    api: Api,
    device: Device,
}

/// What it said, each part as far as it said it: its performance state (0, P0, the fastest), its graphics clock (MHz), how busy
/// it was (%), its power (W) and its temperature (°C).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub pstate: Option<u32>,
    pub core_mhz: Option<u32>,
    pub busy: Option<u32>,
    pub watts: Option<f32>,
    pub celsius: Option<u32>,
}

impl Nvml {
    /// NVML started, and the card named `name` (as its driver names it) found, or its first: None without NVML, or a card.
    pub fn open(name: &str) -> Option<Nvml> {
        let lib = unsafe { LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
        // Each call's address, as the type NVML gives it (the same calling convention as Windows' own, on x64).
        macro_rules! call {
            ($name:literal as $kind:ty) => {
                unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $kind>(GetProcAddress(lib, s!($name))?) }
            };
        }
        let init = call!("nvmlInit_v2" as Init);
        if unsafe { init() } != 0 {
            return None;
        }
        let api = Api {
            count: call!("nvmlDeviceGetCount_v2" as Count),
            by_index: call!("nvmlDeviceGetHandleByIndex_v2" as ByIndex),
            name: call!("nvmlDeviceGetName" as Name),
            clock: call!("nvmlDeviceGetClockInfo" as OfKind),
            utilization: call!("nvmlDeviceGetUtilizationRates" as Busy),
            pstate: call!("nvmlDeviceGetPerformanceState" as One),
            power: call!("nvmlDeviceGetPowerUsage" as One),
            temperature: call!("nvmlDeviceGetTemperature" as OfKind),
        };
        let mut n = 0u32;
        if unsafe { (api.count)(&mut n) } != 0 || n == 0 {
            return None;
        }
        let mut first = None;
        for i in 0..n {
            let mut device: Device = std::ptr::null_mut();
            if unsafe { (api.by_index)(i, &mut device) } != 0 {
                continue;
            }
            first.get_or_insert(device);
            let mut buf = [0u8; 96];
            if unsafe { (api.name)(device, buf.as_mut_ptr(), buf.len() as u32) } == 0 {
                let len = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
                if String::from_utf8_lossy(&buf[..len]).trim() == name.trim() {
                    return Some(Nvml { api, device });
                }
            }
        }
        first.map(|device| Nvml { api, device })
    }

    /// What it says now.
    pub fn stats(&self) -> Stats {
        let one = |f: &dyn Fn(*mut u32) -> Ret| {
            let mut v = 0u32;
            (f(&mut v) == 0).then_some(v)
        };
        let d = self.device;
        let mut u = Utilization::default();
        let busy = (unsafe { (self.api.utilization)(d, &mut u) } == 0).then_some(u.gpu);
        Stats {
            // 32: NVML doesn't know.
            pstate: one(&|v| unsafe { (self.api.pstate)(d, v) }).filter(|p| *p < 16),
            core_mhz: one(&|v| unsafe { (self.api.clock)(d, 0, v) }),
            busy,
            watts: one(&|v| unsafe { (self.api.power)(d, v) }).map(|mw| mw as f32 / 1000.0),
            celsius: one(&|v| unsafe { (self.api.temperature)(d, 0, v) }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the driver says of the first card, if there's an NVIDIA one: run by hand (`--ignored`), it prints it.
    #[test]
    #[ignore = "asks NVIDIA's driver, if there is one"]
    fn the_driver_says() {
        let Some(nvml) = Nvml::open("") else { return };
        let first = nvml.stats();
        eprintln!("{first:?}");
        assert!(first.core_mhz.is_some() && first.pstate.is_some(), "a card that says its clock and its state");
    }
}
