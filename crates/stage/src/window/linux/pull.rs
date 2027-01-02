//! How far the mouse goes while the person pulls a window on a layer. Wayland tells where the mouse is from the corner of the
//! window only, and by the time that is known the window may have moved. So this counts the steps of the mouse itself.

use super::{kwin, spot::Spot};
use gtk::{
    gdk,
    glib::{self, translate::ToGlibPtr},
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
    backend::Backend,
    delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_pointer::WlPointer,
        wl_registry::WlRegistry,
        wl_seat::{self, WlSeat},
    },
};
use wayland_protocols::wp::relative_pointer::zv1::client::{
    zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1,
    zwp_relative_pointer_v1::{Event, ZwpRelativePointerV1},
};

/// The steps since they were last taken.
struct Steps {
    right: f64,
    down: f64,
    manager: ZwpRelativePointerManagerV1,
    /// None while there is no mouse.
    mouse: Option<WlPointer>,
}

impl Dispatch<ZwpRelativePointerV1, ()> for Steps {
    fn event(steps: &mut Self, _: &ZwpRelativePointerV1, event: Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let Event::RelativeMotion { dx, dy, .. } = event {
            (steps.right, steps.down) = (steps.right + dx, steps.down + dy);
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Steps {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlSeat, ()> for Steps {
    /// Mice come and go. Whoever asks for one while there has never been any is thrown out by the desktop.
    fn event(
        steps: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event else { return };
        if !has.contains(wl_seat::Capability::Pointer) {
            steps.mouse = None;
        } else if steps.mouse.is_none() {
            let mouse = seat.get_pointer(handle, ());
            steps.manager.get_relative_pointer(&mouse, handle, ());
            steps.mouse = Some(mouse);
        }
    }
}

delegate_noop!(Steps: ignore WlPointer);
delegate_noop!(Steps: ZwpRelativePointerManagerV1);

struct Counter {
    queue: EventQueue<Steps>,
    steps: Steps,
}

/// It needs the connection of GTK, as only the app that the mouse is over hears of it.
fn count(display: &gdk::Display) -> Option<Counter> {
    let display: *mut gdk::ffi::GdkDisplay = display.to_glib_none().0;
    // SAFETY: only called on Wayland, and GTK keeps its connection for as long as the app runs.
    let backend = unsafe {
        let display = gdk_wayland_sys::gdk_wayland_display_get_wl_display(display.cast());
        Backend::from_foreign_display(display.cast())
    };
    let connection = Connection::from_backend(backend);
    let (globals, mut queue) = registry_queue_init::<Steps>(&connection).ok()?;
    let handle = queue.handle();
    let manager = globals.bind(&handle, 1..=1, ()).ok()?;
    let _seat: WlSeat = globals.bind(&handle, 1..=1, ()).ok()?;
    let mut steps = Steps { right: 0.0, down: 0.0, manager, mouse: None };
    // By then it is known whether there is a mouse.
    queue.roundtrip(&mut steps).ok()?;
    connection.flush().ok()?;
    Some(Counter { queue, steps })
}

thread_local! {
    static COUNTER: RefCell<Option<Option<Counter>>> = const { RefCell::new(None) };
}

/// A window on a layer that the person pulls along.
pub struct Pull {
    spot: Rc<Spot>,
    window: glib::WeakRef<gtk::Window>,
    /// Where in the window it was taken.
    held: Cell<(f64, f64)>,
    /// Where the mouse is on the desktop.
    hand: Cell<(f64, f64)>,
    /// The mouse tells how far it goes. That of some virtual machines does not.
    has_steps: Cell<bool>,
}

impl Pull {
    pub fn new(window: &gtk::Window, spot: &Rc<Spot>) -> Self {
        // It begins to count now, so that the first pull is not missed.
        COUNTER.with_borrow_mut(|counter| counter.get_or_insert_with(|| count(&window.display())).is_some());
        let (held, hand, has_steps) = Default::default();
        Self { spot: spot.clone(), window: window.downgrade(), held, hand, has_steps }
    }

    /// The mouse is at a place in the window, and has come `ahead` since it took hold of it.
    pub fn begin(&self, (x, y): (f64, f64), (ahead_x, ahead_y): (f64, f64)) {
        take();
        let (left, top) = self.spot.at();
        self.has_steps.set(false);
        self.held.set((x - ahead_x, y - ahead_y));
        self.goes_to((left + x, top + y));
    }

    /// The mouse is at a place in the window by now.
    pub fn follow(&self, (x, y): (f64, f64)) {
        let steps = take();
        if steps.is_some_and(|steps| steps != (0.0, 0.0)) {
            self.has_steps.set(true);
        }
        let hand = match (steps, kwin::pointer().filter(|_| !self.has_steps.get())) {
            (_, Some(pointer)) => pointer,
            (Some((right, down)), None) => (self.hand.get().0 + right, self.hand.get().1 + down),
            // It may count from where the window was, and gets there as soon as the mouse is slow.
            (None, None) => {
                let (left, top) = self.spot.at();
                (left + x, top + y)
            }
        };
        self.goes_to(hand);
    }

    fn goes_to(&self, hand: (f64, f64)) {
        let Some(window) = self.window.upgrade() else { return };
        let (hand, held) = (on_screens(&window.display(), hand), self.held.get());
        self.hand.set(hand);
        self.spot.put(hand.0 - held.0, hand.1 - held.1);
    }
}

/// What GTK has read up to now.
fn take() -> Option<(f64, f64)> {
    COUNTER.with_borrow_mut(|counter| {
        let counter = counter.as_mut()?.as_mut()?;
        counter.queue.dispatch_pending(&mut counter.steps).ok()?;
        let steps = &mut counter.steps;
        Some((std::mem::take(&mut steps.right), std::mem::take(&mut steps.down)))
    })
}

/// The mouse stops at the edges of the screens, however far the hand goes on.
fn on_screens(display: &gdk::Display, (x, y): (f64, f64)) -> (f64, f64) {
    let inside = |at: gdk::Rectangle| {
        let clamp = |from: i32, length: i32, at: f64| at.clamp(from.into(), (from + length - 1).into());
        (clamp(at.x(), at.width(), x), clamp(at.y(), at.height(), y))
    };
    let all = (0..display.n_monitors()).filter_map(|i| display.monitor(i)).map(|monitor| inside(monitor.geometry()));
    let away = |at: &(f64, f64)| (at.0 - x).hypot(at.1 - y);
    all.min_by(|a, b| away(a).total_cmp(&away(b))).unwrap_or((x, y))
}
