//! `pms_tap.dll`: what COM asks the TAP for, handed to the library (pms-tap), which is everything else.

#![allow(non_snake_case)]

use std::ffi::c_void;

use windows_core::{GUID, HRESULT};

#[unsafe(no_mangle)]
extern "system" fn DllGetClassObject(rclsid: *const GUID, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    unsafe { pms_tap::class_object(rclsid, riid, ppv) }
}

#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    pms_tap::can_unload_now()
}
