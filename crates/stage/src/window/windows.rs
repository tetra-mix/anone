//! The overlay is a layered window, which takes a picture with alpha as a whole. The renderer needs a window of another
//! kind, so it has one of its own right behind, which all clicks go through.

use crate::{Event, Frame, SIZE, Size, input::Input, overlay::Overlay};
use std::{cell::Cell, rc::Rc, sync::Once, time::Instant};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            LibraryLoader::GetModuleHandleW, Power::*, RemoteDesktop::*, SystemServices::GUID_CONSOLE_DISPLAY_STATE,
        },
        UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};
#[cfg(feature = "ambit")]
use {
    crate::ledge::Ledge,
    std::time::Duration,
    windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
};

#[derive(Clone)]
pub struct Window(Rc<Inner>);

struct Inner {
    overlay: HWND,
    #[cfg(feature = "ambit")]
    picture: HWND,
    display: HPOWERNOTIFY,
    state: Box<State>,
}

/// What the messages of the overlay need. It has to stay where it is.
struct State {
    input: Input,
    #[cfg(feature = "ambit")]
    picture: HWND,
    /// Where the pointer and the window were when a drag began.
    drag: Cell<Option<(POINT, POINT)>>,
    /// How much of a logical pixel of the system one of ours is.
    size: Cell<f64>,
    locked: Cell<bool>,
    display_off: Cell<bool>,
}

const CLASS: PCWSTR = w!("AnoneStage");

impl Window {
    pub fn new(tell: Box<dyn Fn(Event)>) -> Result<Self, String> {
        Self::create(tell).map_err(|error| error.to_string())
    }

    fn create(tell: Box<dyn Fn(Event)>) -> windows::core::Result<Self> {
        // SAFETY: all of this is on one thread, and `state` outlives the windows.
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            static ONCE: Once = Once::new();
            ONCE.call_once(|| {
                RegisterClassExW(&WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(on_message),
                    hInstance: instance,
                    hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
                    lpszClassName: CLASS,
                    ..Default::default()
                });
            });
            let window = |style, owner| {
                let style = style | WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
                CreateWindowExW(style, CLASS, w!("anone"), WS_POPUP, 0, 0, 1, 1, owner, None, Some(instance), None)
            };
            // Without WS_EX_TRANSPARENT this one would take clicks where the overlay lets them through.
            #[cfg(feature = "ambit")]
            let picture = window(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT, None)?;
            // An owned window is always in front of its owner.
            #[cfg(feature = "ambit")]
            let owner = Some(picture);
            #[cfg(not(feature = "ambit"))]
            let owner = None;
            let overlay = window(WINDOW_EX_STYLE(0), owner)?;

            let state = Box::new(State {
                input: Input::new(tell),
                #[cfg(feature = "ambit")]
                picture,
                drag: Cell::new(None),
                size: Cell::new(1.0),
                locked: Cell::new(false),
                display_off: Cell::new(false),
            });
            SetWindowLongPtrW(overlay, GWLP_USERDATA, &raw const *state as isize);
            WTSRegisterSessionNotification(overlay, NOTIFY_FOR_THIS_SESSION)?;
            let display = RegisterPowerSettingNotification(
                overlay.into(),
                &GUID_CONSOLE_DISPLAY_STATE,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )?;
            let window = Self(Rc::new(Inner {
                overlay,
                #[cfg(feature = "ambit")]
                picture,
                display,
                state,
            }));
            window.0.state.place(overlay, 0, 0);
            Ok(window)
        }
    }

    pub fn frame(&self) -> Frame {
        let POINT { x, y } = origin(self.0.overlay);
        let units = self.units();
        Frame { x: x.into(), y: y.into(), width: (SIZE.0 * units).round(), height: (SIZE.1 * units).round() }
    }

    /// What is free of the taskbar on each screen, the main one first.
    pub fn areas(&self) -> Vec<Frame> {
        unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> windows::core::BOOL {
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            // SAFETY: `list` is the vector below, which nothing else uses meanwhile.
            unsafe {
                if GetMonitorInfoW(monitor, &mut info).as_bool() {
                    (*(list.0 as *mut Vec<MONITORINFO>)).push(info);
                }
            }
            true.into()
        }
        let mut monitors: Vec<MONITORINFO> = Vec::new();
        // SAFETY: it calls `add` only before it returns.
        let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut monitors as isize)) };
        monitors.sort_by_key(|monitor| monitor.dwFlags & MONITORINFOF_PRIMARY == 0);
        let frame = |RECT { left, top, right, bottom }: RECT| Frame {
            x: left.into(),
            y: top.into(),
            width: (right - left).into(),
            height: (bottom - top).into(),
        };
        monitors.iter().map(|monitor| frame(monitor.rcWork)).collect()
    }

    pub fn move_to(&self, x: f64, y: f64) {
        self.0.state.place(self.0.overlay, x.round() as i32, y.round() as i32);
    }

    pub fn resize(&self, size: Size) {
        self.0.state.size.set(size.get());
        let POINT { x, y } = origin(self.0.overlay);
        self.0.state.place(self.0.overlay, x, y);
    }

    /// Physical pixels for each logical one.
    pub fn scale(&self) -> f64 {
        self.0.state.scale(self.0.overlay)
    }

    /// How much of a [`Frame`] a logical pixel is.
    pub fn units(&self) -> f64 {
        self.scale()
    }

    pub fn show(&self) {
        // SAFETY: the windows are ours.
        unsafe {
            #[cfg(feature = "ambit")]
            let _ = ShowWindow(self.0.picture, SW_SHOWNOACTIVATE);
            let _ = ShowWindow(self.0.overlay, SW_SHOWNOACTIVATE);
        }
    }

    pub fn hide(&self) {
        // SAFETY: the windows are ours.
        unsafe {
            let _ = ShowWindow(self.0.overlay, SW_HIDE);
            #[cfg(feature = "ambit")]
            let _ = ShowWindow(self.0.picture, SW_HIDE);
        }
    }

    pub fn set_overlay(&self, mut overlay: Overlay) {
        let scale = self.scale();
        // The system lets clicks through where nothing is. This much cannot be seen, but takes them.
        for hit in &overlay.hits {
            let edge = |at: f64| (at * scale).round() as usize;
            for y in edge(hit.y)..edge(hit.y + hit.height).min(overlay.height as usize) {
                let row = y * overlay.width as usize;
                for x in edge(hit.x)..edge(hit.x + hit.width).min(overlay.width as usize) {
                    let alpha = &mut overlay.pixels[(row + x) * 4 + 3];
                    *alpha = (*alpha).max(1);
                }
            }
        }
        for pixel in overlay.pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        // SAFETY: the window is ours and the pixels have the size that is given.
        if let Err(error) = unsafe { show_pixels(self.0.overlay, &overlay) } {
            eprintln!("the overlay could not be shown: {error}");
        }
        self.0.state.input.hits.replace(overlay.hits);
        // The scale may be another one than before.
        let POINT { x, y } = origin(self.0.overlay);
        self.0.state.place(self.0.overlay, x, y);
    }

    /// The system knows from the picture which clicks to let through.
    pub fn follow_pointer(&self) -> bool {
        false
    }
}

#[cfg(feature = "ambit")]
impl Window {
    pub fn surface(&self) -> ambit::Result<ambit::Surface> {
        let Frame { width, height, .. } = self.frame();
        // SAFETY: it has the style that is needed, and the stage lets go of the surface before the window.
        unsafe { ambit::Surface::window(self.0.picture.0, width as i32, height as i32) }
    }

    pub fn is_seen(&self) -> bool {
        !self.0.state.locked.get() && !self.0.state.display_off.get()
    }

    /// The renderer has already handed its picture to the window.
    pub fn show_picture(&self, _: &ambit::Renderer) -> ambit::Result {
        // SAFETY: the window is ours.
        unsafe {
            if !IsWindowVisible(self.0.picture).as_bool() {
                let _ = ShowWindow(self.0.picture, SW_SHOWNOACTIVATE);
            }
        }
        Ok(())
    }

    pub fn clear_picture(&self) {
        // SAFETY: the window is ours.
        let _ = unsafe { ShowWindow(self.0.picture, SW_HIDE) };
    }

    pub fn input(&self) -> &Input {
        &self.0.state.input
    }

    /// Where the pointer is, from the top left of the window in logical pixels. None when the system does not tell.
    pub fn pointer(&self) -> Option<(f64, f64)> {
        let mut at = POINT::default();
        // SAFETY: it only asks. It fails while the screen is locked.
        if unsafe { GetCursorPos(&mut at) }.is_err() {
            return None;
        }
        let (from, scale) = (origin(self.0.overlay), self.scale());
        Some((f64::from(at.x - from.x) / scale, f64::from(at.y - from.y) / scale))
    }

    /// The windows of other apps, the front one first. Only where they are is asked for, not what they are called or show.
    pub fn others(&self) -> Vec<Ledge> {
        unsafe extern "system" fn add(window: HWND, list: LPARAM) -> windows::core::BOOL {
            // SAFETY: `list` is the vector below, which nothing else uses meanwhile.
            unsafe { (*(list.0 as *mut Vec<Ledge>)).extend(ledge(window)) };
            true.into()
        }
        let mut ledges: Vec<Ledge> = Vec::new();
        // SAFETY: it calls `add` only before it returns.
        let _ = unsafe { EnumWindows(Some(add), LPARAM(&raw mut ledges as isize)) };
        ledges
    }

    /// The system tells of all that the pointer does.
    pub fn attend(&self) {}

    /// How long the keyboard and the mouse have been at rest.
    pub fn idle(&self) -> Option<Duration> {
        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        // SAFETY: it only asks, and the size is that of what it fills in.
        let (known, now) =
            unsafe { (GetLastInputInfo(&mut last), windows::Win32::System::SystemInformation::GetTickCount()) };
        // Both start again from 0 after 49 days.
        known.as_bool().then(|| Duration::from_millis(now.wrapping_sub(last.dwTime).into()))
    }

    /// Whether an app fills the screen, as a film, a game or slides do. The system knows, and holds back its own notes then.
    pub fn is_filled(&self) -> bool {
        use windows::Win32::UI::Shell::*;
        // SAFETY: it only asks.
        let state = unsafe { SHQueryUserNotificationState() };
        state.is_ok_and(|state| [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE].contains(&state))
    }

    pub fn reduced_motion(&self) -> bool {
        let mut animates = windows::core::BOOL(1);
        // SAFETY: this is the type that the question is answered with.
        let known = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&raw mut animates).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        known.is_ok() && !animates.as_bool()
    }
}

#[cfg(feature = "ambit")]
fn ledge(window: HWND) -> Option<Ledge> {
    // SAFETY: it only asks, and what is filled in has the size that is given.
    unsafe {
        let mut owner = 0;
        GetWindowThreadProcessId(window, Some(&mut owner));
        let style = WINDOW_EX_STYLE(GetWindowLongPtrW(window, GWL_EXSTYLE) as u32);
        let is_shown = IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool();
        if !is_shown || owner == std::process::id() || window == GetShellWindow() || style.contains(WS_EX_TOOLWINDOW) {
            return None;
        }
        // On another desktop, or an app that the system has put to sleep.
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
        // Without the shadow, which the size of a window would include.
        let mut frame = RECT::default();
        let size = size_of::<RECT>() as u32;
        DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut frame).cast(), size).ok()?;
        let RECT { left, top, right, bottom } = frame;
        let frame =
            Frame { x: left.into(), y: top.into(), width: (right - left).into(), height: (bottom - top).into() };
        (cloaked == 0).then_some(Ledge { id: window.0 as u64, frame })
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        // SAFETY: nobody else has these, and no message comes after the pointer is gone.
        unsafe {
            SetWindowLongPtrW(self.overlay, GWLP_USERDATA, 0);
            let _ = UnregisterPowerSettingNotification(self.display);
            let _ = WTSUnRegisterSessionNotification(self.overlay);
            let _ = DestroyWindow(self.overlay);
            #[cfg(feature = "ambit")]
            let _ = DestroyWindow(self.picture);
        }
    }
}

fn origin(window: HWND) -> POINT {
    let mut rect = RECT::default();
    // SAFETY: it only asks.
    let _ = unsafe { GetWindowRect(window, &mut rect) };
    POINT { x: rect.left, y: rect.top }
}

/// Where the pointer was when the message was sent. By now it may be further along.
fn pointer() -> POINT {
    // SAFETY: it only asks.
    let at = unsafe { GetMessagePos() };
    POINT { x: i32::from(at as i16), y: i32::from((at >> 16) as i16) }
}

/// Gives a layered window its picture: BGRA with premultiplied alpha.
unsafe fn show_pixels(window: HWND, overlay: &Overlay) -> windows::core::Result<()> {
    let size = windows::Win32::Foundation::SIZE { cx: overlay.width as i32, cy: overlay.height as i32 };
    unsafe {
        let memory = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.cx,
                biHeight: -size.cy,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let result = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0).and_then(|bitmap| {
            std::ptr::copy_nonoverlapping(overlay.pixels.as_ptr(), bits.cast(), overlay.pixels.len());
            let before = SelectObject(memory, bitmap.into());
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            };
            let from = POINT::default();
            let result = UpdateLayeredWindow(
                window,
                None,
                None,
                Some(&size),
                Some(memory),
                Some(&from),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(memory, before);
            let _ = DeleteObject(bitmap.into());
            result
        });
        let _ = DeleteDC(memory);
        result
    }
}

impl State {
    fn scale(&self, window: HWND) -> f64 {
        // SAFETY: it only asks.
        f64::from(unsafe { GetDpiForWindow(window) }) / 96.0 * self.size.get()
    }

    /// Moves both windows as one.
    fn place(&self, overlay: HWND, x: i32, y: i32) {
        // SAFETY: the windows are ours.
        unsafe {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            #[cfg(feature = "ambit")]
            {
                let scale = self.scale(overlay);
                let (width, height) = ((SIZE.0 * scale).round() as i32, (SIZE.1 * scale).round() as i32);
                let _ = SetWindowPos(self.picture, None, x, y, width, height, flags);
            }
            // The size comes with the picture.
            let _ = SetWindowPos(overlay, None, x, y, 0, 0, flags | SWP_NOSIZE);
        }
    }

    /// None for what the system is to handle.
    fn on(&self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let logical = || {
            let (pointer, origin, scale) = (pointer(), origin(window), self.scale(window));
            (f64::from(pointer.x - origin.x) / scale, f64::from(pointer.y - origin.y) / scale)
        };
        match message {
            WM_LBUTTONDOWN => {
                let (x, y) = logical();
                self.input.press(x, y, Instant::now());
                // SAFETY: the window is ours.
                unsafe { SetCapture(window) };
            }
            WM_MOUSEMOVE => self.follow(window, logical()),
            WM_LBUTTONUP => {
                // The button may come up further along than the last move.
                self.follow(window, logical());
                self.input.release(Instant::now());
                // SAFETY: the window has it, or this does nothing.
                let _ = unsafe { ReleaseCapture() };
            }
            // Also when something else took the pointer away.
            WM_CAPTURECHANGED => {
                self.input.cancel();
                if self.drag.take().is_some() {
                    self.input.tell(Event::Changed);
                }
            }
            WM_RBUTTONUP => {
                let (x, y) = logical();
                self.input.menu(x, y);
            }
            WM_MOUSEACTIVATE => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_DPICHANGED | WM_DISPLAYCHANGE => self.input.tell(Event::Changed),
            WM_WTSSESSION_CHANGE => {
                match w.0 as u32 {
                    WTS_SESSION_LOCK => self.locked.set(true),
                    WTS_SESSION_UNLOCK => self.locked.set(false),
                    _ => return None,
                }
                self.input.tell(Event::Changed);
            }
            WM_POWERBROADCAST if w.0 as u32 == PBT_POWERSETTINGCHANGE => {
                // SAFETY: this is what comes with the message.
                let setting = unsafe { &*(l.0 as *const POWERBROADCAST_SETTING) };
                if setting.PowerSetting != GUID_CONSOLE_DISPLAY_STATE {
                    return None;
                }
                self.display_off.set(setting.Data[0] == 0);
                self.input.tell(Event::Changed);
                return Some(LRESULT(1));
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn follow(&self, window: HWND, (x, y): (f64, f64)) {
        let pointer = pointer();
        if let Some((ahead_x, ahead_y)) = self.input.moved(x, y) {
            let scale = self.scale(window);
            let from = POINT {
                x: pointer.x - (ahead_x * scale).round() as i32,
                y: pointer.y - (ahead_y * scale).round() as i32,
            };
            self.drag.set(Some((from, origin(window))));
        }
        if let Some((from, origin)) = self.drag.get() {
            self.place(window, origin.x + pointer.x - from.x, origin.y + pointer.y - from.y);
        }
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the pointer is that of `Inner::state` or null, and nobody changes the state while it is borrowed.
    unsafe {
        let state = GetWindowLongPtrW(window, GWLP_USERDATA) as *const State;
        state
            .as_ref()
            .and_then(|state| state.on(window, message, w, l))
            .unwrap_or_else(|| DefWindowProcW(window, message, w, l))
    }
}
