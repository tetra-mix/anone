//! The renderer draws to memory, and GTK paints that behind the web view. It costs more than it does on macOS, but works
//! without a GPU too.

use ambit::{Error, Renderer, Surface};
use gtk::{cairo, prelude::*};
use std::{cell::RefCell, rc::Rc};
use tauri::WebviewWindow;

pub struct Screen {
    window: gtk::ApplicationWindow,
    picture: Rc<RefCell<Option<cairo::ImageSurface>>>,
    painter: Option<gtk::glib::SignalHandlerId>,
}

impl Screen {
    pub fn new(window: &WebviewWindow) -> Result<(Self, Surface), Error> {
        let window = window.gtk_window().map_err(|e| Error::Refused(e.to_string()))?;
        let picture = Rc::<RefCell<Option<cairo::ImageSurface>>>::default();
        let shown = picture.clone();
        let painter = window.connect_draw(move |window, context| {
            if let Some(picture) = &*shown.borrow() {
                let scale = 1.0 / f64::from(window.scale_factor());
                let _ = context.save();
                context.scale(scale, scale);
                let _ = context.set_source_surface(picture, 0.0, 0.0).and_then(|()| context.paint());
                let _ = context.restore();
            }
            gtk::glib::Propagation::Proceed
        });
        let screen = Self { window, picture, painter: Some(painter) };
        let (width, height, _) = screen.size();
        Ok((screen, Surface::offscreen(width, height)?))
    }

    /// Width and height in physical pixels, and how many of them make a logical one.
    pub fn size(&self) -> (i32, i32, f64) {
        let (width, height) = self.window.size();
        let scale = self.window.scale_factor();
        (width * scale, height * scale, f64::from(scale))
    }

    pub fn is_seen(&self) -> bool {
        self.window.is_visible()
    }

    pub fn show(&self, renderer: &Renderer) -> Result<(), Error> {
        let mut pixels = renderer.read()?;
        let (width, height, _) = self.size();
        // Cairo keeps a pixel as one number, with blue lowest.
        for pixel in pixels.as_chunks_mut().0 {
            let [r, g, b, a] = *pixel;
            *pixel = u32::from_be_bytes([a, r, g, b]).to_ne_bytes();
        }
        let picture = cairo::ImageSurface::create_for_data(pixels, cairo::Format::ARgb32, width, height, width * 4)
            .map_err(|e| Error::Refused(e.to_string()))?;
        self.picture.replace(Some(picture));
        self.window.queue_draw();
        Ok(())
    }

    pub fn clear(&self) {
        self.picture.take();
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        if let Some(painter) = self.painter.take() {
            self.window.disconnect(painter);
        }
    }
}

pub fn reduced_motion() -> bool {
    gtk::Settings::default().is_some_and(|settings| !settings.is_gtk_enable_animations())
}
