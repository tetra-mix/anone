use super::{BAND, ROUND};
use crate::Frame;
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSFloatingWindowLevel, NSPanel, NSScreen, NSView, NSWindowAnimationBehavior,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGColor;
use objc2_foundation::NSString;
use objc2_quartz_core::CALayer;

pub struct Glow(Retained<NSPanel>);

impl Glow {
    pub fn new((r, g, b): (u8, u8, u8)) -> Result<Self, String> {
        let main = MainThreadMarker::new().ok_or("this is not the main thread")?;
        let frame = CGRect::new(CGPoint::ZERO, CGSize::new(1.0, 1.0));
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(main),
            frame,
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        // SAFETY: `Retained` lets go of it, so closing must not do that too.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setTitle(&NSString::from_str("anone"));
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setLevel(NSFloatingWindowLevel);
        panel.setHidesOnDeactivate(false);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        panel.setCollectionBehavior(NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle);
        // All clicks go to what is behind it.
        panel.setIgnoresMouseEvents(true);
        let view = NSView::initWithFrame(NSView::alloc(main), frame);
        let layer = CALayer::new();
        let part = |value: u8| f64::from(value) / 255.0;
        layer.setBorderColor(Some(&CGColor::new_srgb(part(r), part(g), part(b), 1.0)));
        layer.setBorderWidth(BAND);
        layer.setCornerRadius(ROUND);
        view.setLayer(Some(&layer));
        view.setWantsLayer(true);
        panel.setContentView(Some(&view));
        Ok(Self(panel))
    }

    pub fn place(&self, frame: Frame) {
        // The system counts from the bottom of the main screen.
        let main = NSScreen::screens(self.0.mtm()).firstObject().map_or(0.0, |screen| screen.frame().size.height);
        let origin = CGPoint::new(frame.x, main - frame.y - frame.height);
        self.0.setFrame_display(CGRect::new(origin, CGSize::new(frame.width, frame.height)), true);
        if !self.0.isVisible() {
            self.0.orderFrontRegardless();
        }
    }
}

impl Drop for Glow {
    fn drop(&mut self) {
        self.0.close();
    }
}
