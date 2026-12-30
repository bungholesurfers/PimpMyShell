//! A window's button on the taskbar, and its place in Alt+Tab, for the two windows there are here: whose it is, and its icon.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICON_BIG, ICON_SMALL, ICONINFO, SM_CXICON, SM_CXSMICON, SendMessageW, WM_SETICON};
use windows_core::BOOL;

use crate::{R, w};

/// The window's button is its own, by `id`, apart from the other's, and isn't to be pinned to the taskbar: this program does nothing
/// when it's started by hand.
pub fn its_own(hwnd: HWND, id: &str) -> R<()> {
    use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_PreventPinning};
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).map_err(w)?;
        // That it can't be pinned goes first: Windows looks as the id's set.
        store.SetValue(&PKEY_AppUserModel_PreventPinning, &PROPVARIANT::from(true)).map_err(w)?;
        store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(id)).map_err(w)
    }
}

/// The window's icons, for its button and Alt+Tab, big and small for its display's scale: `draw` has the pixels of one so many across,
/// a row at a time from the top, each 0xAARRGGBB, not premultiplied.
pub fn icons(hwnd: HWND, draw: impl Fn(i32) -> Vec<u32>) {
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
    for (which, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
        let size = unsafe { GetSystemMetricsForDpi(metric, dpi) }.max(16);
        if let Some(icon) = icon(size, &draw(size)) {
            let had = unsafe { SendMessageW(hwnd, WM_SETICON, Some(WPARAM(which as usize)), Some(LPARAM(icon.0 as isize))) };
            // The one it had, for a display of another scale, is nobody's now.
            if had.0 != 0 {
                let _ = unsafe { DestroyIcon(HICON(had.0 as *mut _)) };
            }
        }
    }
}

fn icon(size: i32, drawn: &[u32]) -> Option<HICON> {
    let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    if drawn.len() != (size * size) as usize {
        return None;
    }
    unsafe {
        let color = CreateDIBSection(None, &head, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        // As many pixels as asked for just now, and nobody else's: GDI's done with it until the icon's made of it.
        std::slice::from_raw_parts_mut(bits.cast::<u32>(), drawn.len()).copy_from_slice(drawn);
        let mask = CreateBitmap(size, size, 1, 1, None);
        let made = CreateIconIndirect(&ICONINFO { fIcon: BOOL(1), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
        let _ = (DeleteObject(mask.into()), DeleteObject(color.into()));
        made.ok()
    }
}

/// Twaterama's icon, `size` pixels across: its logotype's three panels, the middle one square on and lit, and one either side turned to
/// it, taller at its outer edge.
pub fn twaterama(size: i32) -> Vec<u32> {
    // On a square 32 across: what's at a point, if anything, and how light (from its top to its bottom).
    let at = |x: f32, y: f32| -> Option<[f32; 3]> {
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
        let from_middle = (x - 16.0).abs();
        if from_middle <= 6.5 && (9.5..=21.5).contains(&y) {
            return Some(mix([250.0, 252.0, 255.0], [176.0, 205.0, 255.0], (y - 9.5) / 12.0));
        }
        if (8.0..=15.5).contains(&from_middle) {
            let out = (from_middle - 8.0) / 7.5;
            let (top, bottom) = (8.7 - 3.6 * out, 22.4 + 4.4 * out);
            return (top..=bottom).contains(&y).then(|| mix([128.0, 150.0, 190.0], [82.0, 102.0, 150.0], (y - top) / (bottom - top)));
        }
        None
    };
    // Each pixel the middling of a few points in it, for its edges.
    const FINE: i32 = 6;
    let k = 32.0 / size as f32;
    let point = |p: i32, i: i32| (p as f32 + (i as f32 + 0.5) / FINE as f32) * k;
    (0..size * size)
        .map(|n| {
            let hits: Vec<[f32; 3]> = (0..FINE * FINE).filter_map(|i| at(point(n % size, i % FINE), point(n / size, i / FINE))).collect();
            if hits.is_empty() {
                return 0;
            }
            let [r, g, b] = std::array::from_fn(|c| (hits.iter().map(|h| h[c]).sum::<f32>() / hits.len() as f32).round() as u32);
            let alpha = (hits.len() as f32 * 255.0 / (FINE * FINE) as f32).round() as u32;
            alpha << 24 | r << 16 | g << 8 | b
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twaterama_s_icon_is_three_panels_the_middle_one_lit() {
        for size in [16, 20, 24, 32, 48, 64] {
            let px = twaterama(size);
            let at = |x: f32, y: f32| px[((y * size as f32 / 32.0) as i32 * size + (x * size as f32 / 32.0) as i32) as usize];
            let light = |p: u32| (p >> 16 & 0xFF) + (p >> 8 & 0xFF) + (p & 0xFF);
            let (left, middle, right) = (at(4.0, 16.0), at(16.0, 16.0), at(28.0, 16.0));
            assert!([left, middle, right].iter().all(|p| p >> 24 == 255), "{size}: {left:x} {middle:x} {right:x}");
            assert!(light(middle) > light(left) + 150 && light(middle) > light(right) + 150, "{size}");
            assert!(at(0.0, 0.0) == 0 && at(16.0, 2.0) == 0 && at(16.0, 30.0) == 0, "{size}: nothing round them");
        }
    }
}
