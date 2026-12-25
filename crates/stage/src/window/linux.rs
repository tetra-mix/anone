//! GTK puts the picture and the overlay together. The picture comes through memory, which costs more than on the other
//! systems but works without a GPU too.

use crate::{Event, Frame, SIZE, input::Input, overlay::Overlay};
use gtk::{cairo, gdk, glib, prelude::*};
use muda::{ContextMenu, Menu};
#[cfg(feature = "ambit")]
use std::time::Duration;
use std::{cell::RefCell, rc::Rc, time::Instant};

#[derive(Clone)]
pub struct Window(Rc<Inner>);

struct Inner {
    window: gtk::Window,
    input: Rc<Input>,
    layers: Rc<Layers>,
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
        window.set_default_size(SIZE.0 as i32, SIZE.1 as i32);
        window.set_resizable(false);
        window.set_size_request(SIZE.0 as i32, SIZE.1 as i32);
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
        window.add_events(
            gdk::EventMask::BUTTON_PRESS_MASK
                | gdk::EventMask::BUTTON_RELEASE_MASK
                | gdk::EventMask::POINTER_MOTION_MASK,
        );
        let on = input.clone();
        window.connect_button_press_event(move |_, event| {
            let (x, y) = event.position();
            match event.button() {
                1 if event.event_type() == gdk::EventType::ButtonPress => on.press(x, y, Instant::now()),
                3 => on.menu(x, y),
                _ => {}
            }
            glib::Propagation::Stop
        });
        let on = input.clone();
        window.connect_motion_notify_event(move |window, event| {
            let (x, y) = event.position();
            if on.drags() && !event.state().contains(gdk::ModifierType::BUTTON1_MASK) {
                on.release(Instant::now());
            }
            if let Some((ahead_x, ahead_y)) = on.moved(x, y) {
                let (x, y) = event.root();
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
        let on = input.clone();
        // Some window managers put a frame around the window, and give it the shape only if they hear of it after that.
        window.connect_map_event(move |window, _| {
            shape(window, &on);
            glib::Propagation::Proceed
        });
        window.realize();
        Ok(Self(Rc::new(Inner { window, input, layers })))
    }

    pub fn frame(&self) -> Frame {
        let (x, y) = self.0.window.position();
        Frame { x: x.into(), y: y.into(), width: SIZE.0, height: SIZE.1 }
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

    /// Physical pixels for each logical one.
    pub fn scale(&self) -> f64 {
        self.0.window.scale_factor().into()
    }

    /// How much of a [`Frame`] a logical pixel is.
    pub fn units(&self) -> f64 {
        1.0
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
        shape(&self.0.window, &self.0.input);
        self.0.window.queue_draw();
    }

    /// The system knows from the shape which clicks to let through.
    pub fn follow_pointer(&self) -> bool {
        false
    }

    pub fn show_menu(&self, menu: &Menu) {
        menu.show_context_menu_for_gtk_window(&self.0.window, None);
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
        Some((f64::from(x) - frame.x, f64::from(y) - frame.y))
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

    /// How long the keyboard and the mouse have been at rest. Under Wayland the system does not tell: what X11 says there
    /// is only about windows like this one.
    pub fn idle(&self) -> Option<Duration> {
        use x11rb::{connection::Connection, protocol::screensaver::ConnectionExt, rust_connection::RustConnection};
        thread_local! {
            static X11: Option<(RustConnection, usize)> =
                std::env::var_os("WAYLAND_DISPLAY").is_none().then(|| x11rb::connect(None).ok()).flatten();
        }
        X11.with(|x11| {
            let (connection, screen) = x11.as_ref()?;
            let root = connection.setup().roots.get(*screen)?.root;
            let info = connection.screensaver_query_info(root).ok()?.reply().ok()?;
            Some(Duration::from_millis(info.ms_since_user_input.into()))
        })
    }

    pub fn reduced_motion(&self) -> bool {
        gtk::Settings::default().is_some_and(|settings| !settings.is_gtk_enable_animations())
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        // SAFETY: nothing else keeps the window.
        unsafe { self.window.destroy() };
    }
}

/// Clicks outside of what takes them go to what is behind the window.
fn shape(window: &gtk::Window, input: &Input) {
    let region = cairo::Region::create();
    for hit in input.hits.borrow().iter() {
        let area = cairo::RectangleInt::new(hit.x as i32, hit.y as i32, hit.width as i32, hit.height as i32);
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
