//! A panel with two views: the picture in a Metal layer, and the overlay in front of it.

use crate::{
    Event, Frame, SIZE, Size, WINDOW,
    input::Input,
    overlay::{HEAD_TOP, Overlay},
};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSEvent, NSEventModifierFlags, NSFloatingWindowLevel, NSPanel, NSScreen, NSView,
    NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGImage, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSObjectProtocol, NSString};
use objc2_quartz_core::{CALayer, CATransaction, kCAGravityTopLeft};
use std::{cell::Cell, rc::Rc, time::Instant};

#[derive(Clone)]
pub struct Window(Rc<Inner>);

struct Inner {
    panel: Retained<NSPanel>,
    overlay: Retained<OverlayView>,
    input: Rc<Input>,
    #[cfg(feature = "ambit")]
    picture: Picture,
}

define_class!(
    // SAFETY: NSPanel has no rules for its subclasses that this one breaks, and it does not implement Drop.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    struct Panel;

    unsafe impl NSObjectProtocol for Panel {}

    impl Panel {
        /// The system would keep all of the window below the menu bar, also the empty part above the heads.
        #[unsafe(method(constrainFrameRect:toScreen:))]
        fn constrain(&self, frame: CGRect, _screen: Option<&NSScreen>) -> CGRect {
            frame
        }
    }
);

struct Ivars {
    input: Rc<Input>,
    /// Where the pointer and the window were when a drag began.
    drag: Cell<Option<(CGPoint, CGPoint)>>,
    /// How much of a logical pixel of the system one of ours is.
    size: Cell<f64>,
}

define_class!(
    // SAFETY: NSView has no rules for its subclasses that this one breaks, and it does not implement Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct OverlayView;

    unsafe impl NSObjectProtocol for OverlayView {}

    impl OverlayView {
        /// Counts from the top left, as the rest of the app does.
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let at = self.point(event);
            self.ivars().drag.set(None);
            // With a single button, this is how to ask for the menu.
            if event.modifierFlags().contains(NSEventModifierFlags::Control) {
                return self.ivars().input.menu(at.x, at.y);
            }
            self.ivars().input.press(at.x, at.y, Instant::now());
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let Some(window) = self.window() else { return };
            let pointer = NSEvent::mouseLocation();
            let at = self.point(event);
            let Ivars { input, drag, size } = self.ivars();
            let size = size.get();
            if let Some((x, y)) = input.moved(at.x, at.y) {
                let (x, y) = (x * size, y * size);
                // The window counts from the bottom.
                drag.set(Some((CGPoint::new(pointer.x - x, pointer.y + y), window.frame().origin)));
            }
            if let Some((from, origin)) = drag.get() {
                let y = origin.y + pointer.y - from.y;
                let y = highest(pointer, size, self.mtm()).map_or(y, |highest| y.min(highest));
                window.setFrameOrigin(CGPoint::new(origin.x + pointer.x - from.x, y));
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            self.ivars().drag.set(None);
            self.ivars().input.release(Instant::now());
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            let at = self.point(event);
            self.ivars().input.menu(at.x, at.y);
        }
    }
);

impl OverlayView {
    fn new(main: MainThreadMarker, frame: CGRect, input: Rc<Input>) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Ivars { input, drag: Cell::new(None), size: Cell::new(1.0) });
        // SAFETY: this is how a view is made.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    fn point(&self, event: &NSEvent) -> CGPoint {
        let CGPoint { x, y } = self.convertPoint_fromView(event.locationInWindow(), None);
        let size = self.ivars().size.get();
        CGPoint::new(x / size, y / size)
    }
}

impl Window {
    pub fn new(tell: Box<dyn Fn(Event)>) -> Result<Self, String> {
        let main = MainThreadMarker::new().ok_or("this is not the main thread")?;
        let frame = CGRect::new(CGPoint::ZERO, CGSize::new(WINDOW.0, WINDOW.1));
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: this is how a panel is made.
        let panel: Retained<Panel> = unsafe {
            msg_send![
                super(Panel::alloc(main).set_ivars(())),
                initWithContentRect: frame,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        };
        let panel = panel.into_super();
        // SAFETY: `Retained` lets go of it, so closing must not do that too.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setTitle(&NSString::from_str("anone"));
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setLevel(NSFloatingWindowLevel);
        panel.setHidesOnDeactivate(false);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setIgnoresMouseEvents(true);

        let input = Rc::new(Input::new(tell));
        let content = NSView::initWithFrame(NSView::alloc(main), frame);
        panel.setContentView(Some(&content));
        #[cfg(feature = "ambit")]
        let picture = Picture::new(main, &content);
        let overlay = OverlayView::new(main, frame, input.clone());
        let layer = CALayer::new();
        // SAFETY: the constant is there on every version of macOS.
        layer.setContentsGravity(unsafe { kCAGravityTopLeft });
        host(&overlay, &layer);
        content.addSubview(&overlay);
        Ok(Self(Rc::new(Inner {
            panel,
            overlay,
            input,
            #[cfg(feature = "ambit")]
            picture,
        })))
    }

    pub fn frame(&self) -> Frame {
        Frame { height: SIZE.1 * self.units(), ..from_top(self.0.panel.frame()) }
    }

    /// What is free of the menu bar and the Dock on each screen, the main one first.
    pub fn areas(&self) -> Vec<Frame> {
        let screens = NSScreen::screens(self.0.panel.mtm());
        screens.iter().map(|screen| from_top(screen.visibleFrame())).collect()
    }

    pub fn move_to(&self, x: f64, y: f64) {
        self.0.panel.setFrameOrigin(CGPoint::new(x, main_height(self.0.panel.mtm()) - y - WINDOW.1 * self.units()));
    }

    /// The top left stays where it is.
    pub fn resize(&self, size: Size) {
        let Frame { x, y, .. } = self.frame();
        self.0.overlay.ivars().size.set(size.get());
        let all = CGSize::new(WINDOW.0 * size.get(), WINDOW.1 * size.get());
        let origin = CGPoint::new(x, main_height(self.0.panel.mtm()) - y - all.height);
        without_animation(|| {
            self.0.panel.setFrame_display(CGRect::new(origin, all), false);
            self.0.overlay.setFrame(CGRect::new(CGPoint::ZERO, all));
            #[cfg(feature = "ambit")]
            self.0.picture.resize(size.get());
        });
    }

    /// Physical pixels for each logical one.
    pub fn scale(&self) -> f64 {
        self.density() * self.units()
    }

    /// The same for the logical pixels of the system.
    fn density(&self) -> f64 {
        self.0.panel.backingScaleFactor()
    }

    /// How much of a [`Frame`] a logical pixel is.
    pub fn units(&self) -> f64 {
        self.0.overlay.ivars().size.get()
    }

    pub fn show(&self) {
        self.0.panel.orderFrontRegardless();
    }

    pub fn hide(&self) {
        self.0.panel.orderOut(None);
    }

    pub fn set_overlay(&self, overlay: Overlay) {
        let image = image(&overlay);
        self.0.input.hits.replace(overlay.hits);
        let Some(layer) = self.0.overlay.layer() else { return };
        without_animation(|| {
            layer.setContentsScale(self.density());
            // SAFETY: an image is something that a layer can show.
            unsafe { layer.setContents(image.as_deref().map(AsRef::as_ref)) };
        });
    }

    /// Clicks go to what is behind the window, except where a mascot is. The window has to be told each time.
    pub fn follow_pointer(&self) -> bool {
        let Inner { panel, input, overlay, .. } = &*self.0;
        if overlay.ivars().drag.get().is_none() {
            let (x, y) = self.pointer_at();
            let ignores = input.target(x, y).is_none();
            if panel.ignoresMouseEvents() != ignores {
                panel.setIgnoresMouseEvents(ignores);
            }
        }
        true
    }

    /// Where the pointer is, from the top left of the window in logical pixels.
    fn pointer_at(&self) -> (f64, f64) {
        let (pointer, frame) = (NSEvent::mouseLocation(), self.0.panel.frame());
        let (x, y) = (pointer.x - frame.origin.x, frame.origin.y + frame.size.height - pointer.y);
        (x / self.units(), y / self.units())
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.panel.close();
    }
}

/// In this order the layer is ours, and AppKit does not draw into it.
fn host(view: &NSView, layer: &CALayer) {
    view.setLayer(Some(layer));
    view.setWantsLayer(true);
}

fn without_animation(change: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    change();
    CATransaction::commit();
}

/// The height of the screen whose bottom left is where AppKit counts from.
fn main_height(main: MainThreadMarker) -> f64 {
    NSScreen::screens(main).firstObject().map_or(0.0, |screen| screen.frame().size.height)
}

/// How far up the window may be while the pointer is on a screen, so that the heads stay below the menu bar.
fn highest(pointer: CGPoint, size: f64, main: MainThreadMarker) -> Option<f64> {
    let screen = NSScreen::screens(main).iter().find(|screen| {
        let CGRect { origin, size } = screen.frame();
        // At the very top the pointer is on the edge.
        (origin.x..origin.x + size.width).contains(&pointer.x)
            && pointer.y > origin.y
            && pointer.y <= origin.y + size.height
    })?;
    let CGRect { origin, size: visible } = screen.visibleFrame();
    Some(origin.y + visible.height + (HEAD_TOP - WINDOW.1) * size)
}

fn from_top(CGRect { origin, size }: CGRect) -> Frame {
    let main = MainThreadMarker::new().expect("windows are only on the main thread");
    Frame { x: origin.x, y: main_height(main) - origin.y - size.height, width: size.width, height: size.height }
}

fn image(overlay: &Overlay) -> Option<objc2_core_foundation::CFRetained<CGImage>> {
    let (width, height) = (overlay.width as usize, overlay.height as usize);
    let mut pixels = overlay.pixels.clone();
    // SAFETY: the buffer has the size that is given, and the image is a copy of it.
    unsafe {
        let space = CGColorSpace::with_name(Some(kCGColorSpaceSRGB))?;
        let context = CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )?;
        CGBitmapContextCreateImage(Some(&context))
    }
}

#[cfg(feature = "ambit")]
use picture::Picture;

#[cfg(feature = "ambit")]
mod picture {
    use super::*;
    use crate::ledge::Ledge;
    use objc2_app_kit::{NSWindowOcclusionState, NSWorkspace};
    use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CFType};
    use objc2_core_graphics::{
        CGEventSource, CGEventSourceStateID, CGEventType, CGRectMakeWithDictionaryRepresentation,
        CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer,
        kCGWindowNumber, kCGWindowOwnerPID,
    };
    use objc2_quartz_core::CAMetalLayer;
    use std::time::Duration;

    pub struct Picture {
        view: Retained<NSView>,
        layer: Retained<CAMetalLayer>,
    }

    impl Picture {
        pub fn new(main: MainThreadMarker, content: &NSView) -> Self {
            let layer = CAMetalLayer::new();
            // SAFETY: the constant is there on every version of macOS.
            layer.setContentsGravity(unsafe { kCAGravityTopLeft });
            let view = NSView::initWithFrame(NSView::alloc(main), Self::frame(1.0));
            host(&view, &layer);
            view.setHidden(true);
            content.addSubview(&view);
            Self { view, layer }
        }

        /// It is at the top of the window, and views count from the bottom.
        fn frame(size: f64) -> CGRect {
            CGRect::new(CGPoint::new(0.0, (WINDOW.1 - SIZE.1) * size), CGSize::new(SIZE.0 * size, SIZE.1 * size))
        }

        pub fn resize(&self, size: f64) {
            self.view.setFrame(Self::frame(size));
        }
    }

    impl Window {
        pub fn surface(&self) -> ambit::Result<ambit::Surface> {
            let pixels = |length: f64| (length * self.scale()).round() as i32;
            let layer = Retained::as_ptr(&self.0.picture.layer).cast_mut().cast();
            // SAFETY: it is a CAMetalLayer, and windows are only on the main thread.
            unsafe { ambit::Surface::metal(layer, pixels(SIZE.0), pixels(SIZE.1)) }
        }

        /// Not behind something else, or on a screen that sleeps. The system could keep us waiting there.
        pub fn is_seen(&self) -> bool {
            self.0.panel.isVisible() && self.0.panel.occlusionState().contains(NSWindowOcclusionState::Visible)
        }

        /// The renderer has already handed its picture to the layer.
        pub fn show_picture(&self, _: &ambit::Renderer) -> ambit::Result {
            let Picture { view, layer } = &self.0.picture;
            let scale = self.density();
            if layer.contentsScale() != scale {
                without_animation(|| layer.setContentsScale(scale));
            }
            view.setHidden(false);
            Ok(())
        }

        pub fn clear_picture(&self) {
            self.0.picture.view.setHidden(true);
        }

        pub fn input(&self) -> &Input {
            &self.0.input
        }

        /// Where the pointer is, from the top left of the window in logical pixels. None when the system does not tell.
        pub fn pointer(&self) -> Option<(f64, f64)> {
            Some(self.pointer_at())
        }

        /// The windows of other apps, the front one first. Only where they are, and whether they can be seen at all, is
        /// read, which needs no permission, unlike what they are called or show.
        pub fn others(&self) -> Vec<Ledge> {
            let which = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
            let Some(windows) = CGWindowListCopyWindowInfo(which, 0) else { return Vec::new() };
            // SAFETY: this is what the documentation says is in the list.
            let windows: CFRetained<objc2_core_foundation::CFArray<CFDictionary<CFString, CFType>>> =
                unsafe { CFRetained::cast_unchecked(windows) };
            let own = i64::from(std::process::id());
            windows.iter().filter_map(|window| ledge(&window, own)).collect()
        }

        /// The system tells of all that the pointer does.
        pub fn attend(&self) {}

        /// How long the keyboard and the mouse have been at rest. This is one number that any app may ask for: it needs no
        /// permission, unlike what is typed.
        pub fn idle(&self) -> Option<Duration> {
            let any = CGEventType(u32::MAX);
            let seconds = CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::CombinedSessionState, any);
            Duration::try_from_secs_f64(seconds).ok()
        }

        /// Whether the front window of another app fills the screen that this one is on, as a film or slides do. Where the
        /// system gives such a window a space of its own, this one is not there, and not seen either.
        pub fn is_filled(&self) -> bool {
            let Some(screen) = self.0.panel.screen().map(|screen| from_top(screen.frame())) else { return false };
            let middle = (screen.x + screen.width / 2.0, screen.y + screen.height / 2.0);
            self.others()
                .iter()
                .find(|ledge| ledge.frame.has(middle))
                .is_some_and(|ledge| ledge.frame.contains(&screen))
        }

        pub fn reduced_motion(&self) -> bool {
            NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
        }
    }

    fn ledge(window: &CFDictionary<CFString, CFType>, own: i64) -> Option<Ledge> {
        let value = |key: &CFString| window.get(key)?.downcast::<CFNumber>().ok();
        let number = |key: &CFString| value(key)?.as_i64();
        // SAFETY: the constants are there on every version of macOS.
        let (id, layer, owner, bounds, alpha) =
            unsafe { (kCGWindowNumber, kCGWindowLayer, kCGWindowOwnerPID, kCGWindowBounds, kCGWindowAlpha) };
        // Those of the system are on other layers.
        if number(layer)? != 0 || number(owner)? == own {
            return None;
        }
        // Some apps lay a window that nobody can see over their title bar. It would seem to cover the edge below it.
        if value(alpha).and_then(|alpha| alpha.as_f64()) == Some(0.0) {
            return None;
        }
        let bounds = window.get(bounds)?;
        let mut frame = CGRect::ZERO;
        // SAFETY: the rectangle is there to be filled in.
        if !unsafe { CGRectMakeWithDictionaryRepresentation(bounds.downcast_ref::<CFDictionary>(), &mut frame) } {
            return None;
        }
        // These count from the top already.
        let CGRect { origin, size } = frame;
        let frame = Frame { x: origin.x, y: origin.y, width: size.width, height: size.height };
        Some(Ledge { id: number(id)? as u64, frame })
    }
}
