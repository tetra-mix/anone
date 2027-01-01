use super::{BAND, ROUND};
use crate::{
    Frame,
    window::spot::{Spot, is_ours_to_put},
};
use gtk::{cairo, gdk, glib, prelude::*};
use std::{f64::consts::FRAC_PI_2, rc::Rc};

pub struct Glow(gtk::Window, Rc<Spot>);

impl Glow {
    pub fn new(color: (u8, u8, u8)) -> Result<Self, String> {
        // Window managers leave this kind alone, so that it gets exactly the place that it asks for.
        let kind = if is_ours_to_put() { gtk::WindowType::Toplevel } else { gtk::WindowType::Popup };
        let window = gtk::Window::new(kind);
        window.set_decorated(false);
        window.set_title("anone");
        window.set_app_paintable(true);
        window.set_accept_focus(false);
        window.set_type_hint(gdk::WindowTypeHint::Notification);
        if let Some(visual) = GtkWindowExt::screen(&window).and_then(|screen| screen.rgba_visual()) {
            window.set_visual(Some(&visual));
        }
        window.connect_draw(move |window, context| {
            let _ = paint(context, color, f64::from(window.allocated_width()), f64::from(window.allocated_height()));
            glib::Propagation::Stop
        });
        let spot = Spot::new(&window);
        window.realize();
        // All clicks go to what is behind it.
        window.input_shape_combine_region(Some(&cairo::Region::create()));
        Ok(Self(window, spot))
    }

    pub fn place(&self, frame: Frame) {
        let (width, height) = (frame.width.round().max(1.0) as i32, frame.height.round().max(1.0) as i32);
        self.0.set_size_request(width, height);
        self.0.resize(width, height);
        self.1.put(frame.x, frame.y);
        if !self.0.is_visible() {
            self.0.show();
            self.0.input_shape_combine_region(Some(&cairo::Region::create()));
        }
    }
}

impl Drop for Glow {
    fn drop(&mut self) {
        // SAFETY: nothing else keeps the window.
        unsafe { self.0.destroy() };
    }
}

fn paint(context: &cairo::Context, (r, g, b): (u8, u8, u8), width: f64, height: f64) -> Result<(), cairo::Error> {
    context.set_operator(cairo::Operator::Source);
    context.set_source_rgba(0.0, 0.0, 0.0, 0.0);
    context.paint()?;
    context.set_operator(cairo::Operator::Over);
    let (inset, round) = (BAND / 2.0, ROUND - BAND / 2.0);
    let (left, top, right, bottom) = (inset + round, inset + round, width - inset - round, height - inset - round);
    for (x, y, turn) in [(right, top, -1.0), (right, bottom, 0.0), (left, bottom, 1.0), (left, top, 2.0)] {
        context.arc(x, y, round, turn * FRAC_PI_2, (turn + 1.0) * FRAC_PI_2);
    }
    context.close_path();
    context.set_source_rgb(f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0);
    context.set_line_width(BAND);
    context.stroke()
}
