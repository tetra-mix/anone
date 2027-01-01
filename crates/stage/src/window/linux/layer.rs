//! The layers of wlr-layer-shell, which most desktops with Wayland have and GNOME does not. A window on one of them stays
//! above those of other apps, and goes exactly where it wants to. The library gtk-layer-shell is asked to do it.

use crate::Frame;
use gtk::{gdk, glib::translate::ToGlibPtr, prelude::*};
use libloading::Library;
use std::{
    ffi::{CStr, c_int, c_uint, c_void},
    sync::OnceLock,
};

type Ptr = *mut c_void;

/// From gtk-layer-shell.h.
struct Api {
    is_supported: unsafe extern "C" fn() -> c_int,
    init_for_window: unsafe extern "C" fn(Ptr),
    set_namespace: unsafe extern "C" fn(Ptr, *const std::ffi::c_char),
    set_layer: unsafe extern "C" fn(Ptr, c_int),
    set_monitor: unsafe extern "C" fn(Ptr, Ptr),
    set_anchor: unsafe extern "C" fn(Ptr, c_int, c_int),
    set_margin: unsafe extern "C" fn(Ptr, c_int, c_int),
    set_exclusive_zone: unsafe extern "C" fn(Ptr, c_int),
    set_keyboard_mode: unsafe extern "C" fn(Ptr, c_int),
    protocol_version: unsafe extern "C" fn() -> c_uint,
}

/// Above the windows of other apps, but below one that fills the screen.
const TOP: c_int = 2;
const LEFT_EDGE: c_int = 0;
const TOP_EDGE: c_int = 2;
/// Counted from the edge of the screen, whatever panels are there.
const OVER_PANELS: c_int = -1;
const NAMESPACE: &CStr = c"anone";

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    let load = || -> Result<Api, libloading::Error> {
        // SAFETY: the types are those of the header. The library is never let go of.
        unsafe {
            let library = Box::leak(Box::new(Library::new("libgtk-layer-shell.so.0")?));
            Ok(Api {
                is_supported: *library.get(b"gtk_layer_is_supported\0")?,
                init_for_window: *library.get(b"gtk_layer_init_for_window\0")?,
                set_namespace: *library.get(b"gtk_layer_set_namespace\0")?,
                set_layer: *library.get(b"gtk_layer_set_layer\0")?,
                set_monitor: *library.get(b"gtk_layer_set_monitor\0")?,
                set_anchor: *library.get(b"gtk_layer_set_anchor\0")?,
                set_margin: *library.get(b"gtk_layer_set_margin\0")?,
                set_exclusive_zone: *library.get(b"gtk_layer_set_exclusive_zone\0")?,
                set_keyboard_mode: *library.get(b"gtk_layer_set_keyboard_mode\0")?,
                protocol_version: *library.get(b"gtk_layer_get_protocol_version\0")?,
            })
        }
    };
    API.get_or_init(|| load().ok()).as_ref()
}

/// Whether the library is there. It may be asked before GTK runs.
pub fn is_installed() -> bool {
    api().is_some()
}

pub fn is_supported() -> bool {
    // SAFETY: GTK runs.
    api().is_some_and(|api| unsafe { (api.is_supported)() } != 0)
}

fn raw(window: &gtk::Window) -> Ptr {
    let window: *mut gtk::ffi::GtkWindow = window.to_glib_none().0;
    window.cast()
}

/// Before the window is shown.
pub fn adopt(window: &gtk::Window) {
    let Some(api) = api() else { return };
    let window = raw(window);
    // SAFETY: it is a window of GTK on the main thread.
    unsafe {
        (api.init_for_window)(window);
        (api.set_namespace)(window, NAMESPACE.as_ptr());
        (api.set_layer)(window, TOP);
        (api.set_anchor)(window, LEFT_EDGE, 1);
        (api.set_anchor)(window, TOP_EDGE, 1);
        (api.set_exclusive_zone)(window, OVER_PANELS);
        (api.set_keyboard_mode)(window, Keys::None as c_int);
    }
}

/// Whether what the person types goes to a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keys {
    None = 0,
    /// It does, and with most desktops whatever else the person clicks.
    Always = 1,
    /// It does until they turn to another window. There are desktops that wait for a click on the window first.
    OnDemand = 2,
}

pub fn set_keys(window: &gtk::Window, keys: Keys) {
    /// Before that there were only the other two, and KDE takes `Always` for what this is.
    const KNOWS_ON_DEMAND: c_uint = 4;
    if let Some(api) = api() {
        // SAFETY: it is a window of GTK on the main thread.
        unsafe {
            let is_old = (api.protocol_version)() < KNOWS_ON_DEMAND;
            let keys = if keys == Keys::OnDemand && is_old { Keys::Always } else { keys };
            (api.set_keyboard_mode)(raw(window), keys as c_int);
        }
    }
}

/// Every layer is that of one screen. `was` is the one that the window is on.
pub fn put(window: &gtk::Window, frame: Frame, was: Option<&gdk::Monitor>) -> Option<gdk::Monitor> {
    let monitor = nearest(&window.display(), frame)?;
    let api = api()?;
    let at = monitor.geometry();
    let is_new = was != Some(&monitor);
    // SAFETY: both are objects of GTK on the main thread.
    unsafe {
        if is_new {
            let monitor: *mut gdk::ffi::GdkMonitor = monitor.to_glib_none().0;
            (api.set_monitor)(raw(window), monitor.cast());
        }
        (api.set_margin)(raw(window), LEFT_EDGE, frame.x.round() as c_int - at.x());
        (api.set_margin)(raw(window), TOP_EDGE, frame.y.round() as c_int - at.y());
    }
    Some(monitor)
}

/// The screen that the middle of a place is on, or is closest to.
fn nearest(display: &gdk::Display, frame: Frame) -> Option<gdk::Monitor> {
    let (x, y) = (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
    let away = |monitor: &gdk::Monitor| {
        let at = monitor.geometry();
        let beyond =
            |from: i32, length: i32, at: f64| (f64::from(from) - at).max(at - f64::from(from + length)).max(0.0);
        beyond(at.x(), at.width(), x).hypot(beyond(at.y(), at.height(), y))
    };
    let monitors = (0..display.n_monitors()).filter_map(|i| display.monitor(i));
    monitors.min_by(|a, b| away(a).total_cmp(&away(b)))
}
