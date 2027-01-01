//! What the GPU draws the mascots to on Wayland: a surface of its own right behind that of the window, which GTK draws what the
//! mascots say and their signs to. GTK keeps what it draws in memory, and the picture would have to go there and back.

use crate::SIZE;
use gtk::{
    glib::{self, translate::ToGlibPtr},
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    rc::Rc,
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    backend::{Backend, ObjectId},
    delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry::WlRegistry, wl_subcompositor::WlSubcompositor,
        wl_subsurface::WlSubsurface, wl_surface::WlSurface,
    },
};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};

pub struct Canvas {
    window: glib::WeakRef<gtk::Window>,
    connection: Connection,
    handle: QueueHandle<Nothing>,
    layers: WlSubcompositor,
    surface: WlSurface,
    viewport: WpViewport,
    /// It is to be seen for as long as there is this.
    place: Rc<RefCell<Option<WlSubsurface>>>,
    /// Nothing has been drawn to it yet.
    is_new: Cell<bool>,
}

/// None of what is used here tells anything that matters.
struct Nothing;

impl Dispatch<WlRegistry, GlobalListContents> for Nothing {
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

delegate_noop!(Nothing: WlCompositor);
delegate_noop!(Nothing: WlSubcompositor);
delegate_noop!(Nothing: WlSubsurface);
delegate_noop!(Nothing: WlRegion);
delegate_noop!(Nothing: WpViewporter);
delegate_noop!(Nothing: WpViewport);
delegate_noop!(Nothing: ignore WlSurface);

impl Canvas {
    /// None when this is not Wayland, or not all of what it needs.
    pub fn new(window: &gtk::Window) -> Option<Self> {
        let display = window.display();
        if !display.backend().is_wayland() {
            return None;
        }
        let display: *mut gtk::gdk::ffi::GdkDisplay = display.to_glib_none().0;
        // SAFETY: this is Wayland, and GTK keeps its connection for as long as the app runs.
        let backend = unsafe {
            let display = gdk_wayland_sys::gdk_wayland_display_get_wl_display(display.cast());
            Backend::from_foreign_display(display.cast())
        };
        let connection = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<Nothing>(&connection).ok()?;
        let handle = queue.handle();
        let compositor: WlCompositor = globals.bind(&handle, 1..=4, ()).ok()?;
        let layers = globals.bind(&handle, 1..=1, ()).ok()?;
        let viewporter: WpViewporter = globals.bind(&handle, 1..=1, ()).ok()?;
        let surface = compositor.create_surface(&handle, ());
        // All clicks are for the window.
        let none = compositor.create_region(&handle, ());
        surface.set_input_region(Some(&none));
        none.destroy();
        let viewport = viewporter.get_viewport(&surface, &handle, ());
        viewport.set_destination(SIZE.0 as i32, SIZE.1 as i32);
        let place = Rc::<RefCell<Option<WlSubsurface>>>::default();
        let placed = place.clone();
        // GTK makes the window anew when it is shown the next time.
        window.connect_unmap(move |_| leave(&placed));
        Some(Self {
            window: window.downgrade(),
            connection,
            handle,
            layers,
            surface,
            viewport,
            place,
            is_new: Cell::new(true),
        })
    }

    /// For a new renderer. An error when the GPU cannot draw here, and also when the last renderer got nowhere.
    pub fn surface(&self, (width, height): (i32, i32)) -> ambit::Result<ambit::Surface> {
        /// Something in between has failed without a picture.
        const NO: &str = "nothing could be drawn to the window";
        if !self.is_new.replace(false) {
            return Err(ambit::Error::Refused(NO.into()));
        }
        let display = self.connection.backend().display_ptr().cast::<c_void>();
        // SAFETY: GTK keeps the connection, and the surface is never destroyed.
        unsafe { ambit::Surface::wayland(display, self.surface.id().as_ptr().cast(), width, height) }
    }

    /// How large the next picture is to be seen, whatever it has in pixels.
    pub fn resize(&self, (width, height): (i32, i32)) {
        self.viewport.set_destination(width.max(1), height.max(1));
    }

    /// There is a picture.
    pub fn show(&self) {
        self.is_new.set(true);
        if self.place.borrow().is_some() {
            return;
        }
        let Some(window) = self.window.upgrade() else { return };
        let Some(parent) = window.window().filter(|_| window.is_mapped()).and_then(|window| self.parent(&window))
        else {
            return;
        };
        let place = self.layers.get_subsurface(&self.surface, &parent, &self.handle, ());
        place.place_below(&parent);
        // The GPU shows a picture when it is ready, and does not wait for GTK to draw.
        place.set_desync();
        self.place.replace(Some(place));
        let _ = self.connection.flush();
        // It begins with the next picture of the window.
        window.queue_draw();
    }

    pub fn hide(&self) {
        leave(&self.place);
        let _ = self.connection.flush();
    }

    fn parent(&self, window: &gtk::gdk::Window) -> Option<WlSurface> {
        let window: *mut gtk::gdk::ffi::GdkWindow = window.to_glib_none().0;
        // SAFETY: this is Wayland, and the window is there. Its surface is only used until this returns to GTK.
        unsafe {
            let surface = gdk_wayland_sys::gdk_wayland_window_get_wl_surface(window.cast());
            let id = ObjectId::from_ptr(WlSurface::interface(), surface.cast()).ok()?;
            WlSurface::from_id(&self.connection, id).ok()
        }
    }
}

fn leave(place: &RefCell<Option<WlSubsurface>>) {
    if let Some(place) = place.take() {
        place.destroy();
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // The surface itself stays: a renderer may still have it, and there is one window in the life of an app.
        self.hide();
    }
}
