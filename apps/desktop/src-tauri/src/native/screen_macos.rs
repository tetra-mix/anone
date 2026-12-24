//! A Metal layer in a view of its own, behind the web view in the same window.

use ambit::{Error, Renderer, Surface};
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSView, NSWindow, NSWindowOcclusionState, NSWindowOrderingMode, NSWorkspace,
};
use objc2_quartz_core::{CAMetalLayer, CATransaction, kCAGravityTopLeft};
use tauri::WebviewWindow;

pub struct Screen {
    window: Retained<NSWindow>,
    view: Retained<NSView>,
    layer: Retained<CAMetalLayer>,
}

impl Screen {
    pub fn new(window: &WebviewWindow) -> Result<(Self, Surface), Error> {
        let main = MainThreadMarker::new().ok_or_else(|| Error::Refused("this is not the main thread".into()))?;
        let window = window.ns_window().map_err(|e| Error::Refused(e.to_string()))?;
        // SAFETY: it is the NSWindow of a window that is open, and this is the main thread.
        let window = unsafe { Retained::retain(window.cast::<NSWindow>()) }
            .ok_or_else(|| Error::Refused("the window is gone".into()))?;
        let content = window.contentView().ok_or_else(|| Error::Refused("the window is empty".into()))?;

        let layer = CAMetalLayer::new();
        // SAFETY: the constant is there on every version of macOS.
        layer.setContentsGravity(unsafe { kCAGravityTopLeft });
        let view = NSView::initWithFrame(NSView::alloc(main), content.bounds());
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        // In this order the layer is ours, and AppKit does not draw into it.
        view.setLayer(Some(&layer));
        view.setWantsLayer(true);
        view.setHidden(true);
        content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, None);

        let screen = Self { window, view, layer };
        let (width, height, _) = screen.size();
        // SAFETY: it is a CAMetalLayer, and this is the main thread.
        let surface = unsafe { Surface::metal(Retained::as_ptr(&screen.layer).cast_mut().cast(), width, height)? };
        Ok((screen, surface))
    }

    /// Width and height in physical pixels, and how many of them make a logical one.
    pub fn size(&self) -> (i32, i32, f64) {
        let scale = self.window.backingScaleFactor();
        let size = self.view.bounds().size;
        let pixels = |length: f64| ((length * scale).round() as i32).max(1);
        (pixels(size.width), pixels(size.height), scale)
    }

    /// Not behind something else, on another space or on a screen that sleeps. The system could keep us waiting there.
    pub fn is_seen(&self) -> bool {
        self.window.isVisible() && self.window.occlusionState().contains(NSWindowOcclusionState::Visible)
    }

    /// The renderer has already handed its picture to the layer.
    pub fn show(&self, _: &Renderer) -> Result<(), Error> {
        let scale = self.window.backingScaleFactor();
        if self.layer.contentsScale() != scale {
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            self.layer.setContentsScale(scale);
            CATransaction::commit();
        }
        self.view.setHidden(false);
        Ok(())
    }

    pub fn clear(&self) {
        self.view.setHidden(true);
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.view.removeFromSuperview();
    }
}

pub fn reduced_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}
