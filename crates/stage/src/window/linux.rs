//! GTK puts the picture and the overlay together. The picture comes through memory, which costs more than on the other
//! systems but works without a GPU too.

use crate::{Event, Frame, SIZE, Size, WINDOW, input::Input, overlay::Overlay};
use gtk::{cairo, gdk, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};
#[cfg(feature = "ambit")]
use {
    crate::ledge::Ledge,
    std::time::Duration,
    x11rb::{connection::Connection, rust_connection::RustConnection},
};

#[derive(Clone)]
pub struct Window(Rc<Inner>);

struct Inner {
    window: gtk::Window,
    input: Rc<Input>,
    layers: Rc<Layers>,
    /// How much of a logical pixel of the system one of ours is.
    size: Rc<Cell<f64>>,
}

/// From the back to the front.
#[derive(Default)]
struct Layers {
    picture: RefCell<Option<cairo::ImageSurface>>,
    overlay: RefCell<Option<cairo::ImageSurface>>,
}

impl Window {
    pub fn new(tell: Box<dyn Fn(Event)>) -> Result<Self, String> {
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title("anone");
        window.set_default_size(WINDOW.0 as i32, WINDOW.1 as i32);
        window.set_resizable(false);
        window.set_size_request(WINDOW.0 as i32, WINDOW.1 as i32);
        window.set_decorated(false);
        window.set_app_paintable(true);
        window.set_keep_above(true);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        window.set_accept_focus(false);
        window.stick();
        if let Some(visual) = GtkWindowExt::screen(&window).and_then(|screen| screen.rgba_visual()) {
            window.set_visual(Some(&visual));
        }
        // It goes with the app, not on its own.
        window.connect_delete_event(|_, _| glib::Propagation::Stop);

        let layers = Rc::<Layers>::default();
        let shown = layers.clone();
        window.connect_draw(move |window, context| {
            let _ = paint(&shown, context, f64::from(window.scale_factor()));
            glib::Propagation::Stop
        });

        let input = Rc::new(Input::new(tell));
        let size = Rc::new(Cell::new(1.0));
        let ours = |(x, y): (f64, f64), size: &Cell<f64>| (x / size.get(), y / size.get());
        window.add_events(
            gdk::EventMask::BUTTON_PRESS_MASK
                | gdk::EventMask::BUTTON_RELEASE_MASK
                | gdk::EventMask::POINTER_MOTION_MASK,
        );
        let (on, by) = (input.clone(), size.clone());
        window.connect_button_press_event(move |_, event| {
            let (x, y) = ours(event.position(), &by);
            match event.button() {
                1 if event.event_type() == gdk::EventType::ButtonPress => on.press(x, y, Instant::now()),
                3 => on.menu(x, y),
                _ => {}
            }
            glib::Propagation::Stop
        });
        let (on, by) = (input.clone(), size.clone());
        window.connect_motion_notify_event(move |window, event| {
            let (x, y) = ours(event.position(), &by);
            if on.drags() && !event.state().contains(gdk::ModifierType::BUTTON1_MASK) {
                on.release(Instant::now());
            }
            if let Some((ahead_x, ahead_y)) = on.moved(x, y) {
                let (x, y) = event.root();
                let (ahead_x, ahead_y) = (ahead_x * by.get(), ahead_y * by.get());
                window.begin_move_drag(1, (x - ahead_x) as i32, (y - ahead_y) as i32, event.time());
            }
            glib::Propagation::Stop
        });
        let on = input.clone();
        window.connect_button_release_event(move |_, event| {
            if event.button() == 1 {
                on.release(Instant::now());
            }
            glib::Propagation::Stop
        });
        let on = input.clone();
        window.connect_configure_event(move |_, _| {
            on.tell(Event::Changed);
            false
        });
        let (on, by) = (input.clone(), size.clone());
        // Some window managers put a frame around the window, and give it the shape only if they hear of it after that.
        window.connect_map_event(move |window, _| {
            shape(window, &on, by.get());
            glib::Propagation::Proceed
        });
        window.realize();
        Ok(Self(Rc::new(Inner { window, input, layers, size })))
    }

    pub fn frame(&self) -> Frame {
        let (x, y) = self.0.window.position();
        Frame { x: x.into(), y: y.into(), width: SIZE.0 * self.units(), height: SIZE.1 * self.units() }
    }

    /// What is free of panels on each screen, the main one first.
    pub fn areas(&self) -> Vec<Frame> {
        let display = self.0.window.display();
        let mut monitors: Vec<_> = (0..display.n_monitors()).filter_map(|i| display.monitor(i)).collect();
        monitors.sort_by_key(|monitor| !monitor.is_primary());
        let frame = |area: gdk::Rectangle| Frame {
            x: area.x().into(),
            y: area.y().into(),
            width: area.width().into(),
            height: area.height().into(),
        };
        monitors.iter().map(|monitor| frame(monitor.workarea())).collect()
    }

    pub fn move_to(&self, x: f64, y: f64) {
        self.0.window.move_(x.round() as i32, y.round() as i32);
    }

    pub fn resize(&self, size: Size) {
        self.0.size.set(size.get());
        let pixels = |length: f64| (length * size.get()).round() as i32;
        self.0.window.set_size_request(pixels(WINDOW.0), pixels(WINDOW.1));
        // It does not get smaller by itself.
        self.0.window.resize(pixels(WINDOW.0), pixels(WINDOW.1));
        // Now and not later, or the window manager would take it for a reason to find another place after the next move.
        self.0.window.check_resize();
    }

    /// Physical pixels for each logical one.
    pub fn scale(&self) -> f64 {
        f64::from(self.0.window.scale_factor()) * self.units()
    }

    /// How much of a [`Frame`] a logical pixel is.
    pub fn units(&self) -> f64 {
        self.0.size.get()
    }

    pub fn show(&self) {
        self.0.window.show();
    }

    pub fn hide(&self) {
        self.0.window.hide();
    }

    pub fn set_overlay(&self, overlay: Overlay) {
        let Overlay { width, height, pixels, hits } = overlay;
        self.0.layers.overlay.replace(surface(pixels, width as i32, height as i32).ok());
        self.0.input.hits.replace(hits);
        shape(&self.0.window, &self.0.input, self.units());
        self.0.window.queue_draw();
    }

    /// The system knows from the shape which clicks to let through.
    pub fn follow_pointer(&self) -> bool {
        false
    }
}

#[cfg(feature = "ambit")]
impl Window {
    pub fn surface(&self) -> ambit::Result<ambit::Surface> {
        ambit::Surface::offscreen(SIZE.0 as i32, SIZE.1 as i32)
    }

    pub fn is_seen(&self) -> bool {
        self.0.window.is_visible()
    }

    pub fn show_picture(&self, renderer: &ambit::Renderer) -> ambit::Result {
        let (width, height) = renderer.size();
        let picture =
            surface(renderer.read()?, width, height).map_err(|error| ambit::Error::Refused(error.to_string()))?;
        self.0.layers.picture.replace(Some(picture));
        self.0.window.queue_draw();
        Ok(())
    }

    pub fn clear_picture(&self) {
        if self.0.layers.picture.take().is_some() {
            self.0.window.queue_draw();
        }
    }

    pub fn input(&self) -> &Input {
        &self.0.input
    }

    /// Where the pointer is, from the top left of the window in logical pixels. None when the system does not tell.
    pub fn pointer(&self) -> Option<(f64, f64)> {
        let pointer = self.0.window.display().default_seat().and_then(|seat| seat.pointer());
        let (_, x, y) = pointer?.position();
        let frame = self.frame();
        Some(((f64::from(x) - frame.x) / self.units(), (f64::from(y) - frame.y) / self.units()))
    }

    /// While the window manager moves the window, it keeps to itself when the button comes up.
    pub fn attend(&self) {
        let display = self.0.window.display();
        let pointer = display.default_seat().and_then(|seat| seat.pointer());
        let Some((pointer, root)) = pointer.zip(display.default_screen().root_window()) else { return };
        if self.0.input.drags() && !root.device_position(&pointer).3.contains(gdk::ModifierType::BUTTON1_MASK) {
            self.0.input.release(Instant::now());
        }
    }

    /// The windows of other apps, the front one first. Only where they are is asked for, not what they are called or show.
    pub fn others(&self) -> Vec<Ledge> {
        on_x11(others).unwrap_or_default()
    }

    /// How long the keyboard and the mouse have been at rest.
    pub fn idle(&self) -> Option<Duration> {
        use x11rb::protocol::screensaver::ConnectionExt;
        on_x11(|connection, root| {
            let info = connection.screensaver_query_info(root).ok()?.reply().ok()?;
            Some(Duration::from_millis(info.ms_since_user_input.into()))
        })
    }

    /// Whether the front window of another app fills the screen that this one is on, as a film or slides do.
    pub fn is_filled(&self) -> bool {
        let Some(window) = self.0.window.window() else { return false };
        let Some(screen) = self.0.window.display().monitor_at_window(&window).map(|monitor| monitor.geometry()) else {
            return false;
        };
        let has = |connection: &RustConnection, front: u32| {
            use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
            let atom = |name: &str| Some(connection.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom);
            let (state, full) = (atom("_NET_WM_STATE")?, atom("_NET_WM_STATE_FULLSCREEN")?);
            let states = connection.get_property(false, front, state, AtomEnum::ATOM, 0, 64).ok()?.reply().ok()?;
            Some(states.value32()?.any(|state| state == full))
        };
        let middle = |from: i32, length: i32| f64::from(from) + f64::from(length) / 2.0;
        let middle = (middle(screen.x(), screen.width()), middle(screen.y(), screen.height()));
        let front = self.others().into_iter().find(|ledge| ledge.frame.has(middle));
        front.and_then(|front| on_x11(|connection, _| has(connection, front.id as u32))).unwrap_or(false)
    }

    pub fn reduced_motion(&self) -> bool {
        gtk::Settings::default().is_some_and(|settings| !settings.is_gtk_enable_animations())
    }
}

/// Nothing under Wayland, where the system does not tell: what X11 says there is only about windows like this one.
#[cfg(feature = "ambit")]
fn on_x11<T>(ask: impl FnOnce(&RustConnection, u32) -> Option<T>) -> Option<T> {
    thread_local! {
        static X11: Option<(RustConnection, usize)> =
            std::env::var_os("WAYLAND_DISPLAY").is_none().then(|| x11rb::connect(None).ok()).flatten();
    }
    X11.with(|x11| {
        let (connection, screen) = x11.as_ref()?;
        ask(connection, connection.setup().roots.get(*screen)?.root)
    })
}

#[cfg(feature = "ambit")]
fn others(connection: &RustConnection, root: u32) -> Option<Vec<Ledge>> {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, MapState};
    let atom = |name: &str| Some(connection.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom);
    let list = |window, name, kind: AtomEnum| -> Option<Vec<u32>> {
        let reply = connection.get_property(false, window, atom(name)?, kind, 0, 4096).ok()?.reply().ok()?;
        Some(reply.value32()?.collect())
    };
    let (normal, dialog) = (atom("_NET_WM_WINDOW_TYPE_NORMAL")?, atom("_NET_WM_WINDOW_TYPE_DIALOG")?);
    let own = std::process::id();
    let look = |window: u32| -> Option<Ledge> {
        let is_shown = connection.get_window_attributes(window).ok()?.reply().ok()?.map_state == MapState::VIEWABLE;
        let types = list(window, "_NET_WM_WINDOW_TYPE", AtomEnum::ATOM).unwrap_or_default();
        let is_window = types.is_empty() || types.contains(&normal) || types.contains(&dialog);
        let is_ours = list(window, "_NET_WM_PID", AtomEnum::CARDINAL).is_some_and(|pid| pid == [own]);
        if !is_shown || !is_window || is_ours {
            return None;
        }
        let size = connection.get_geometry(window).ok()?.reply().ok()?;
        let at = connection.translate_coordinates(window, root, 0, 0).ok()?.reply().ok()?;
        // What the window manager puts around it, or how much around it is only its shadow.
        let sides = |name| {
            let sides = list(window, name, AtomEnum::CARDINAL).and_then(|sides| <[u32; 4]>::try_from(sides).ok());
            sides.unwrap_or_default().map(f64::from)
        };
        let (frame, shadow) = (sides("_NET_FRAME_EXTENTS"), sides("_GTK_FRAME_EXTENTS"));
        let [left, right, top, bottom] = std::array::from_fn(|side| frame[side] - shadow[side]);
        let frame = Frame {
            x: f64::from(at.dst_x) - left,
            y: f64::from(at.dst_y) - top,
            width: f64::from(size.width) + left + right,
            height: f64::from(size.height) + top + bottom,
        };
        Some(Ledge { id: window.into(), frame })
    };
    let windows = list(root, "_NET_CLIENT_LIST_STACKING", AtomEnum::WINDOW)?;
    Some(windows.into_iter().rev().filter_map(look).collect())
}

impl Drop for Inner {
    fn drop(&mut self) {
        // SAFETY: nothing else keeps the window.
        unsafe { self.window.destroy() };
    }
}

/// Clicks outside of what takes them go to what is behind the window.
fn shape(window: &gtk::Window, input: &Input, size: f64) {
    let pixels = |length: f64| (length * size) as i32;
    let region = cairo::Region::create();
    for hit in input.hits.borrow().iter() {
        let area = cairo::RectangleInt::new(pixels(hit.x), pixels(hit.y), pixels(hit.width), pixels(hit.height));
        let _ = region.union_rectangle(&area);
    }
    window.input_shape_combine_region(Some(&region));
}

fn paint(layers: &Layers, context: &cairo::Context, scale: f64) -> Result<(), cairo::Error> {
    context.set_operator(cairo::Operator::Source);
    context.set_source_rgba(0.0, 0.0, 0.0, 0.0);
    context.paint()?;
    context.set_operator(cairo::Operator::Over);
    context.scale(1.0 / scale, 1.0 / scale);
    for layer in [&layers.picture, &layers.overlay] {
        if let Some(layer) = &*layer.borrow() {
            context.set_source_surface(layer, 0.0, 0.0)?;
            context.paint()?;
        }
    }
    Ok(())
}

/// From RGBA with premultiplied alpha. Cairo keeps a pixel as one number, with blue lowest.
fn surface(mut pixels: Vec<u8>, width: i32, height: i32) -> Result<cairo::ImageSurface, cairo::Error> {
    for pixel in pixels.as_chunks_mut().0 {
        let [r, g, b, a] = *pixel;
        *pixel = u32::from_be_bytes([a, r, g, b]).to_ne_bytes();
    }
    cairo::ImageSurface::create_for_data(pixels, cairo::Format::ARgb32, width, height, width * 4)
}
