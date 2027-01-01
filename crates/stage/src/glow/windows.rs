use super::BAND;
use crate::Frame;
use std::sync::Once;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

/// A window in one color, cut to a band.
pub struct Glow(HWND);

const CLASS: PCWSTR = w!("AnoneGlow");

impl Glow {
    pub fn new((r, g, b): (u8, u8, u8)) -> Result<Self, String> {
        // SAFETY: all of this is on one thread. The brush goes with the class, which stays.
        let window = unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None).map_err(|error| error.to_string())?.into();
            static ONCE: Once = Once::new();
            ONCE.call_once(|| {
                RegisterClassExW(&WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(on_message),
                    hInstance: instance,
                    hbrBackground: CreateSolidBrush(COLORREF(u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16)),
                    lpszClassName: CLASS,
                    ..Default::default()
                });
            });
            // All clicks go to what is behind it.
            let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            CreateWindowExW(style, CLASS, w!("anone"), WS_POPUP, 0, 0, 1, 1, None, None, Some(instance), None)
        };
        let glow = Self(window.map_err(|error| error.to_string())?);
        // SAFETY: the window is ours.
        unsafe { SetLayeredWindowAttributes(glow.0, COLORREF(0), 255, LWA_ALPHA) }.map_err(|e| e.to_string())?;
        Ok(glow)
    }

    pub fn place(&self, frame: Frame) {
        let (x, y) = (frame.x.round() as i32, frame.y.round() as i32);
        let (width, height) = (frame.width.round() as i32, frame.height.round() as i32);
        // SAFETY: the window is ours, and it takes over the region that it is given.
        unsafe {
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            let _ = SetWindowPos(self.0, Some(HWND_TOPMOST), x, y, width, height, flags);
            let band = (BAND * f64::from(GetDpiForWindow(self.0)) / 96.0).round() as i32;
            let outside = CreateRectRgn(0, 0, width, height);
            let inside = CreateRectRgn(band, band, width - band, height - band);
            CombineRgn(Some(outside), Some(outside), Some(inside), RGN_DIFF);
            let _ = DeleteObject(inside.into());
            SetWindowRgn(self.0, Some(outside), true);
        }
    }
}

impl Drop for Glow {
    fn drop(&mut self) {
        // SAFETY: nobody else has it.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: this is what it is called with.
    unsafe { DefWindowProcW(window, message, w, l) }
}
