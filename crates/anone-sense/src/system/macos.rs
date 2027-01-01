//! Where windows are comes from the window server, which tells everyone. Their titles come from the accessibility tree, and what they look
//! like from ScreenCaptureKit.

use crate::{
    eyes::{App, Clear, Eyes, Frame, Now, Refusal, WindowRef},
    picture::Picture,
};
use block2::RcBlock;
use objc2::{AnyThread, runtime::AnyClass};
use objc2_app_kit::NSRunningApplication;
use objc2_application_services::{
    AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions, AXUIElement, kAXTrustedCheckOptionPrompt,
};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect, ConcreteType,
};
use objc2_core_graphics::{
    CGDataProvider, CGImage, CGPreflightScreenCaptureAccess, CGRectMakeWithDictionaryRepresentation,
    CGRequestScreenCaptureAccess, CGSessionCopyCurrentDictionary, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
};
use objc2_foundation::NSError;
use objc2_screen_capture_kit::{SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration};
use std::{ffi::c_void, ptr::NonNull, sync::mpsc, time::Duration};

/// An app that hangs is not waited for.
const PATIENCE: f32 = 1.0;
const PATIENCE_FOR_A_PICTURE: Duration = Duration::from_secs(3);
/// A picture need not be any higher than this, for what is made of it.
const HIGHEST: f64 = 640.0;
/// Smaller ones are of no use to anybody, and can often not even be seen.
const SMALLEST: f64 = 40.0;

type Info = CFDictionary<CFString, CFType>;

pub struct MacEyes;

pub fn is_trusted(asks: bool) -> bool {
    if !asks {
        // SAFETY: it only asks.
        return unsafe { AXIsProcessTrusted() };
    }
    // SAFETY: the key is there on every version of macOS, and goes with a boolean.
    unsafe {
        let options = CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(true)]);
        AXIsProcessTrustedWithOptions(Some(options.as_opaque()))
    }
}

impl Eyes for MacEyes {
    fn windows(&mut self) -> Vec<WindowRef> {
        let which = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
        let Some(windows) = CGWindowListCopyWindowInfo(which, 0) else { return vec![] };
        // SAFETY: this is what the documentation says is in the list.
        let windows: CFRetained<CFArray<Info>> = unsafe { CFRetained::cast_unchecked(windows) };
        windows.iter().filter_map(|window| window_ref(&window)).collect()
    }

    fn now(&mut self) -> Now {
        Now { front: self.windows().into_iter().next(), is_locked: is_locked(), types_secret: Some(types_secret()) }
    }

    fn title(&mut self, clear: Clear) -> Result<Option<String>, Refusal> {
        let element = element(clear.window())?;
        Ok(text(&element, "AXTitle"))
    }

    fn picture(&mut self, clear: Clear) -> Result<Picture, Refusal> {
        if !may_see() {
            return Err(Refusal::Unreadable);
        }
        picture(clear.window()).ok_or(Refusal::Unreadable)
    }
}

pub fn may_see() -> bool {
    CGPreflightScreenCaptureAccess()
}

pub fn ask_to_see() {
    CGRequestScreenCaptureAccess();
}

/// Of this window alone, even if something lies over it. Before macOS 14 there is no such way.
fn picture(window: &WindowRef) -> Option<Picture> {
    AnyClass::get(c"SCScreenshotManager")?;
    let (tell, told) = mpsc::channel();
    let id = window.id;
    let (width, height) = (window.frame.width, window.frame.height);
    let scale = (HIGHEST / height).min(1.0);
    let found = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        // SAFETY: it is there or null, and stays for as long as this runs.
        let Some(content) = (unsafe { content.as_ref() }) else { return };
        // SAFETY: it only asks, and all of these are new and used nowhere else.
        unsafe {
            let Some(window) = content.windows().iter().find(|window| u64::from(window.windowID()) == id) else {
                return;
            };
            let filter = SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &window);
            let how = SCStreamConfiguration::new();
            how.setWidth((width * scale) as usize);
            how.setHeight((height * scale) as usize);
            how.setShowsCursor(false);
            how.setIgnoreShadowsSingleWindow(true);
            let tell = tell.clone();
            let taken = RcBlock::new(move |image: *mut CGImage, _: *mut NSError| {
                let _ = tell.send(image.as_ref().and_then(pixels));
            });
            SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(&filter, &how, Some(&taken));
        }
    });
    // SAFETY: the block lives until it has been called.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            true, true, &found,
        );
    }
    drop(found);
    told.recv_timeout(PATIENCE_FOR_A_PICTURE).ok().flatten()
}

/// It comes with blue first.
fn pixels(image: &CGImage) -> Option<Picture> {
    let image = Some(image);
    if CGImage::bits_per_pixel(image) != 32 {
        return None;
    }
    let data = CGDataProvider::data(CGImage::data_provider(image).as_deref())?;
    Picture::new(
        CGImage::width(image),
        CGImage::height(image),
        CGImage::bytes_per_row(image),
        &data.to_vec(),
        [2, 1, 0],
    )
}

fn window_ref(window: &Info) -> Option<WindowRef> {
    let number = |key: &CFString| window.get(key)?.downcast_ref::<CFNumber>()?.as_f64();
    // SAFETY: the constants are there on every version of macOS.
    let (id, layer, owner, bounds, alpha) =
        unsafe { (kCGWindowNumber, kCGWindowLayer, kCGWindowOwnerPID, kCGWindowBounds, kCGWindowAlpha) };
    let process = number(owner)? as u32;
    // Those of the system are on other layers.
    if number(layer)? != 0.0 || process == std::process::id() || number(alpha) == Some(0.0) {
        return None;
    }
    let bounds = window.get(bounds)?;
    let mut rect = CGRect::ZERO;
    // SAFETY: the rectangle is there to be filled in.
    if !unsafe { CGRectMakeWithDictionaryRepresentation(bounds.downcast_ref::<CFDictionary>(), &mut rect) } {
        return None;
    }
    let CGRect { origin, size } = rect;
    if size.width < SMALLEST || size.height < SMALLEST {
        return None;
    }
    let frame = Frame { x: origin.x, y: origin.y, width: size.width, height: size.height };
    let (started, app) = match started(process) {
        Some(started) => (started, app(process)),
        None => (0, App { id: String::new(), name: String::new() }),
    };
    Some(WindowRef { id: number(id)? as u64, process, started, app, frame })
}

fn app(process: u32) -> App {
    let running = NSRunningApplication::runningApplicationWithProcessIdentifier(process as i32);
    let of = |name: Option<String>| name.unwrap_or_default();
    App {
        id: of(running.as_ref().and_then(|app| app.bundleIdentifier()).map(|id| id.to_string())),
        name: of(running.as_ref().and_then(|app| app.localizedName()).map(|name| name.to_string())),
    }
}

/// In microseconds.
fn started(process: u32) -> Option<u64> {
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    // SAFETY: all of it may be zero, and it is filled in up to the size that is given.
    let (info, filled) = unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let filled = libc::proc_pidinfo(process as i32, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size);
        (info, filled)
    };
    (filled == size).then_some(info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec)
}

fn is_locked() -> Option<bool> {
    let session = CGSessionCopyCurrentDictionary()?;
    // SAFETY: this is what the documentation says is in there.
    let session: CFRetained<Info> = unsafe { CFRetained::cast_unchecked(session) };
    let says = |key| session.get(&CFString::from_static_str(key)).is_some_and(|value| is_yes(&value));
    // The first is only there while it is locked. Without the second someone else is at the screen.
    Some(says("CGSSessionScreenIsLocked") || !says("kCGSSessionOnConsoleKey"))
}

fn is_yes(value: &CFType) -> bool {
    value.downcast_ref::<CFBoolean>().is_some_and(CFBoolean::as_bool)
        || value.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64).is_some_and(|number| number != 0)
}

/// The system keeps what is typed from other apps, as it does for passwords in any app.
fn types_secret() -> bool {
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn IsSecureEventInputEnabled() -> u8;
    }
    // SAFETY: it only asks.
    unsafe { IsSecureEventInputEnabled() != 0 }
}

/// The window in the tree that is this very one on the screen.
fn element(window: &WindowRef) -> Result<CFRetained<AXUIElement>, Refusal> {
    if !is_trusted(false) {
        return Err(Refusal::Unreadable);
    }
    // SAFETY: a process that is gone only makes the questions fail.
    let app = unsafe {
        let app = AXUIElement::new_application(window.process as i32);
        app.set_messaging_timeout(PATIENCE);
        app
    };
    elements(&app, "AXWindows")
        .into_iter()
        .find(|element| number_of(element) == Some(window.id))
        .ok_or(Refusal::Unreadable)
}

/// The number that the window server has for it. There is no public way to ask. To go by place and size instead could mean another
/// window that lies right below. Should this be gone one day, nothing is read.
fn number_of(element: &AXUIElement) -> Option<u64> {
    type Ask = unsafe extern "C" fn(&AXUIElement, *mut u32) -> AXError;
    // SAFETY: this has been its type since it is there.
    unsafe {
        let ask = libc::dlsym(libc::RTLD_DEFAULT, c"_AXUIElementGetWindow".as_ptr());
        let ask: Ask = std::mem::transmute::<*mut c_void, Option<Ask>>(ask)?;
        let mut number = 0;
        (ask(element, &mut number) == AXError::Success).then_some(number.into())
    }
}

fn value(element: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut value: *const CFType = std::ptr::null();
    // SAFETY: there is a place for the value, and it is ours once it is there.
    unsafe {
        let error = element.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut value));
        let value = NonNull::new(value.cast_mut()).map(|value| CFRetained::from_raw(value));
        value.filter(|_| error == AXError::Success)
    }
}

fn attribute<T: ConcreteType>(element: &AXUIElement, name: &str) -> Option<CFRetained<T>> {
    value(element, name)?.downcast().ok()
}

fn text(element: &AXUIElement, name: &str) -> Option<String> {
    attribute::<CFString>(element, name).map(|text| text.to_string())
}

fn elements(element: &AXUIElement, name: &str) -> Vec<CFRetained<AXUIElement>> {
    attribute::<CFArray>(element, name)
        .map(|values| {
            // SAFETY: all that is in the list is some object.
            let values: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(values) };
            values.iter().filter_map(|value| value.downcast().ok()).collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::tests::{check, folder};
    use std::process::Command;

    const SOURCE: &str = r#"
import AppKit
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let window = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 500, height: 400), styleMask: [.titled], backing: .buffered, defer: false)
window.title = "青い海"
let red = NSView(frame: NSRect(x: 0, y: 0, width: 500, height: 200))
red.wantsLayer = true
red.layer!.backgroundColor = NSColor(srgbRed: 0.9, green: 0.24, blue: 0.16, alpha: 1).cgColor
window.contentView!.addSubview(red)
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(nil)
app.activate(ignoringOtherApps: true)
app.run()
"#;

    #[test]
    #[ignore = "it opens a window, and has to be allowed to read others"]
    fn reads_a_real_window() {
        let (source, program) = (folder().join("window.swift"), folder().join("window"));
        std::fs::write(&source, SOURCE).unwrap();
        assert!(Command::new("swiftc").arg(source).arg("-o").arg(&program).status().unwrap().success());
        assert!(is_trusted(false), "the system does not allow it");
        assert!(may_see(), "the system does not allow pictures");
        check(MacEyes, Command::new(program));
    }
}
