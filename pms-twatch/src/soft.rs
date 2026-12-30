//! The streams' decoders: decoding on the processor, beside the card, and what one that's late does about it.
//!
//! A card's video decoder gets through so many pictures a second and no more, whatever else the card has to spare, and it's one
//! queue for everybody: with one stream too many, every stream on it falls behind, not the last alone. So what's over is decoded
//! on the processor, by the same decoder of Windows', which does either.
//!
//! The Media Engine has no switch for that but one that takes it off the card altogether, drawing too. It asks the device manager
//! it's given for the card's video decoder, though, and decodes on the processor where there's none: so it's given a manager
//! (`without_decoder`) that is the real one in everything but that.
//!
//! Left to itself, the decoder then splits every picture among as many threads as there are processors, which costs more than
//! it's worth with many streams at once. With two, a stream of 720p60 costs about a quarter less, a third of a processor; one
//! would do for it, but not for 1080p60. The Media Engine makes its decoder itself, by its class, and hands nobody a way to it: so the class is
//! answered here (`ours`), for this process alone, with Windows' own decoder set to use them.
//!
//! And one that's late is kept from giving up (`noticed`). The Media Engine tells it how late every frame was, and has no switch for
//! that. For every sixty or so late in a row it goes a step further: less care with each frame, then skipping those no other's made
//! from, till it's on time again; and in the end it shows the first of each segment and nothing else, for good. So it's let do all
//! of that but the last.

use std::sync::{Once, OnceLock};

use windows::Win32::Foundation::{E_NOINTERFACE, HANDLE, S_OK};
use windows::Win32::Graphics::Direct3D11::ID3D11VideoDevice;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoRegisterClassObject, IClassFactory, IClassFactory_Impl, REGCLS_MULTIPLEUSE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Variant::VARIANT;
use windows_core::{BOOL, GUID, HRESULT, IUnknown, Interface, Ref, implement};

use crate::{R, say, w};

/// Windows' H.264 decoder (CLSID_CMSH264DecoderMFT), and the library it's in.
const H264: GUID = GUID::from_u128(0x62CE7E72_4C71_4D20_B15D_452831A87D9D);

/// How many threads a decoder on the processor uses: the fewest that keep up with 1080p60.
const THREADS: i32 = 2;

/// Makes Windows' decoder, for whoever asks this process for one.
#[implement(IClassFactory)]
struct Ours(IClassFactory);

impl IClassFactory_Impl for Ours_Impl {
    fn CreateInstance(&self, outer: Ref<IUnknown>, iid: *const GUID, out: *mut *mut core::ffi::c_void) -> windows_core::Result<()> {
        unsafe {
            let made: IUnknown = self.0.CreateInstance(outer.as_ref())?;
            // It's as good a decoder without: only dearer. It counts for nothing on the card.
            if let Ok(api) = made.cast::<ICodecAPI>() {
                let _ = api.SetValue(&CODECAPI_AVDecNumWorkerThreads, &VARIANT::from(THREADS));
            }
            our_way(&made);
            made.query(&*iid, out).ok()
        }
    }
    fn LockServer(&self, lock: BOOL) -> windows_core::Result<()> {
        unsafe { self.0.LockServer(lock.as_bool()) }
    }
}

/// The table of a decoder's `IMFQualityAdvise2`, as Windows has it.
static WINDOWS_OWN: OnceLock<IMFQualityAdvise2_Vtbl> = OnceLock::new();

/// What a decoder does with a notice of how late a frame of its was: as Windows' own does, but never more than the frames no other
/// is made from are skipped.
unsafe extern "system" fn noticed(this: *mut core::ffi::c_void, event: *mut core::ffi::c_void, flags: *mut u32) -> HRESULT {
    let Some(own) = WINDOWS_OWN.get() else { return S_OK };
    unsafe {
        let answer = (own.NotifyQualityEvent)(this, event, flags);
        let mut mode = MF_DROP_MODE_NONE;
        if (own.base__.GetDropMode)(this, &mut mode).is_ok() && mode.0 > MF_DROP_MODE_1.0 {
            let _ = (own.base__.SetDropMode)(this, MF_DROP_MODE_1);
        }
        answer
    }
}

/// Has `decoder` answer with `noticed`. Its class can't be made part of an object of ours, so it's this one interface of this one
/// object that's answered here: its table's changed for a copy of it with that in it.
fn our_way(decoder: &IUnknown) {
    static TABLE: OnceLock<IMFQualityAdvise2_Vtbl> = OnceLock::new();
    // One without it isn't told how late it is.
    let Ok(advise) = decoder.cast::<IMFQualityAdvise2>() else { return };
    // An interface is a pointer to an object whose first word points to its table, which every decoder of the class shares.
    let object = advise.as_raw() as *mut *const IMFQualityAdvise2_Vtbl;
    unsafe {
        WINDOWS_OWN.get_or_init(|| core::ptr::read(*object));
        *object = TABLE.get_or_init(|| IMFQualityAdvise2_Vtbl { NotifyQualityEvent: noticed, ..core::ptr::read(*object) });
    }
}

/// Has every H.264 decoder this process makes from now on use few threads, and never give up. Once; without it they
/// use many, and may.
pub(crate) fn ours() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if let Err(e) = register() {
            say(&format!("note decoder: as Windows has it, on many threads, and a late one may show a frame a segment from then on: {e}"));
        }
    });
}

fn register() -> R<()> {
    type GetClassObject = unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut core::ffi::c_void) -> HRESULT;
    unsafe {
        let library = LoadLibraryExW(windows_core::w!("msmpeg2vdec.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).map_err(w)?;
        let get = GetProcAddress(library, windows_core::s!("DllGetClassObject")).ok_or("its library has no class")?;
        let get: GetClassObject = core::mem::transmute(get);
        let mut windows_own = core::ptr::null_mut();
        get(&H264, &IClassFactory::IID, &mut windows_own).ok().map_err(w)?;
        let ours: IClassFactory = Ours(IClassFactory::from_raw(windows_own)).into();
        CoRegisterClassObject(&H264, &ours, CLSCTX_INPROC_SERVER, REGCLS_MULTIPLEUSE).map(|_| ()).map_err(w)
    }
}

/// `manager`, but for the card's video decoder: whoever asks for that is told there's none, and does without.
pub(crate) fn without_decoder(manager: IMFDXGIDeviceManager) -> IMFDXGIDeviceManager {
    NoDecoder(manager).into()
}

#[implement(IMFDXGIDeviceManager)]
struct NoDecoder(IMFDXGIDeviceManager);

impl IMFDXGIDeviceManager_Impl for NoDecoder_Impl {
    fn CloseDeviceHandle(&self, device: HANDLE) -> windows_core::Result<()> {
        unsafe { self.0.CloseDeviceHandle(device) }
    }
    fn GetVideoService(&self, device: HANDLE, iid: *const GUID, out: *mut *mut core::ffi::c_void) -> windows_core::Result<()> {
        unsafe {
            if *iid == ID3D11VideoDevice::IID {
                return Err(E_NOINTERFACE.into());
            }
            (Interface::vtable(&self.0).GetVideoService)(Interface::as_raw(&self.0), device, iid, out).ok()
        }
    }
    fn LockDevice(&self, device: HANDLE, iid: *const GUID, out: *mut *mut core::ffi::c_void, wait: BOOL) -> windows_core::Result<()> {
        unsafe { (Interface::vtable(&self.0).LockDevice)(Interface::as_raw(&self.0), device, iid, out, wait).ok() }
    }
    fn OpenDeviceHandle(&self) -> windows_core::Result<HANDLE> {
        unsafe { self.0.OpenDeviceHandle() }
    }
    fn ResetDevice(&self, device: Ref<IUnknown>, token: u32) -> windows_core::Result<()> {
        unsafe { self.0.ResetDevice(device.as_ref(), token) }
    }
    fn TestDevice(&self, device: HANDLE) -> windows_core::Result<()> {
        unsafe { self.0.TestDevice(device) }
    }
    fn UnlockDevice(&self, device: HANDLE, save: BOOL) -> windows_core::Result<()> {
        unsafe { self.0.UnlockDevice(device, save.as_bool()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};

    /// One of Windows' decoders made as the Media Engine makes them, ready to decode.
    unsafe fn decoder() -> IMFTransform {
        unsafe {
            let decoder: IMFTransform = CoCreateInstance(&H264, None, CLSCTX_INPROC_SERVER).unwrap();
            let kind = MFCreateMediaType().unwrap();
            kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
            kind.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).unwrap();
            kind.SetUINT64(&MF_MT_FRAME_SIZE, (1280 << 32) | 720).unwrap();
            decoder.SetInputType(0, &kind, 0).unwrap();
            decoder.SetOutputType(0, &decoder.GetOutputAvailableType(0, 0).unwrap(), 0).unwrap();
            decoder.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).unwrap();
            decoder
        }
    }

    #[test]
    fn a_decoder_made_here_uses_few_threads_and_doesnt_give_up_when_its_late() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap();
            register().unwrap();
            // Two: they share a table.
            for _ in 0..2 {
                let decoder = decoder();
                let threads = decoder.cast::<ICodecAPI>().unwrap().GetValue(&CODECAPI_AVDecNumWorkerThreads).unwrap();
                assert_eq!(i32::try_from(&threads).unwrap(), THREADS);
                let advise = decoder.cast::<IMFQualityAdvise2>().unwrap();
                // Half a second late, for twice as many frames as it takes Windows' own to give up.
                let late = MFCreateMediaEvent(MEQualityNotify.0 as u32, &MF_QUALITY_NOTIFY_SAMPLE_LAG, S_OK, Some(&PROPVARIANT::from(5_000_000i64))).unwrap();
                let mut most = 0;
                for _ in 0..1000 {
                    advise.NotifyQualityEvent(&late).unwrap();
                    most = most.max(advise.GetDropMode().unwrap().0);
                }
                assert_eq!(most, MF_DROP_MODE_1.0, "it skips what it can do without, and no more");
            }
        }
    }
}
