//! Keeps each closed window of macOS until the app has heard that it is gone.
//!
//! tao tells windows apart by their address, and says that one is gone a moment after that address is free again. A window that
//! opens in between can get the same one. Then that one is taken away in place of the other, which never goes: for Tauri it is still
//! open, so a click on the mascot would only bring a bubble to the front that nobody can see.

use objc2::{rc::Retained, runtime::NSObject};
use std::sync::Mutex;
use tauri::{
    Window, WindowEvent, Wry,
    plugin::{Builder, TauriPlugin},
};

struct Kept(#[allow(dead_code)] Retained<NSObject>);

// SAFETY: it is only made and let go of on the main thread, where Tauri calls what is below.
unsafe impl Send for Kept {}

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("keep").on_window_ready(keep).build()
}

fn keep(window: Window) {
    // It may have been closed already.
    let Ok(address) = window.ns_window() else { return };
    // SAFETY: it is an NSWindow, which is an object, and it is there for as long as this runs.
    let Some(kept) = (unsafe { Retained::retain(address.cast::<NSObject>()) }) else { return };
    let kept = Mutex::new(Some(Kept(kept)));
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            drop(kept.lock().unwrap().take());
        }
    });
}
