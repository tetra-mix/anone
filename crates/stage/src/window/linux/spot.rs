//! Puts a window somewhere on the desktop, in whichever way this desktop has for that.

use super::{
    gnome,
    layer::{self, Keys},
    session::{self, Kind},
};
use crate::Frame;
use gtk::{gdk, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

/// Where a window is, for the desktops that do not tell.
pub struct Spot {
    window: glib::WeakRef<gtk::Window>,
    /// By this the extension of GNOME knows which window is meant.
    title: String,
    at: Cell<(f64, f64)>,
    monitor: RefCell<Option<gdk::Monitor>>,
    /// Whoever wants to know what the person does with it: that they move it, or let go of it. Not all desktops say so.
    hears: RefCell<Option<Hears>>,
}

type Hears = Box<dyn Fn(Told)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    Moved,
    Dropped,
}

thread_local! {
    static ALL: RefCell<Vec<Weak<Spot>>> = const { RefCell::new(Vec::new()) };
    static NEXT: Cell<u32> = const { Cell::new(0) };
}

impl Spot {
    /// Before the window is shown.
    pub fn new(window: &gtk::Window) -> Rc<Self> {
        let number = NEXT.replace(NEXT.get() + 1);
        let title = format!("anone {number}");
        match session::kind() {
            Kind::Layers => layer::adopt(window),
            Kind::Shell => {
                window.set_title(&title);
                gnome::start();
            }
            Kind::X11 | Kind::Bare => {}
        }
        let spot = Rc::new(Self {
            window: window.downgrade(),
            title,
            at: Cell::default(),
            monitor: RefCell::default(),
            hears: RefCell::default(),
        });
        ALL.with_borrow_mut(|all| {
            all.retain(|spot| spot.strong_count() > 0);
            all.push(Rc::downgrade(&spot));
        });
        spot
    }

    pub fn at(&self) -> (f64, f64) {
        match (session::kind(), self.window.upgrade()) {
            (Kind::X11, Some(window)) => {
                let (x, y) = window.position();
                (x.into(), y.into())
            }
            _ => self.at.get(),
        }
    }

    pub fn put(&self, x: f64, y: f64) {
        let Some(window) = self.window.upgrade() else { return };
        // The same everywhere, so that whoever asks gets what the system makes of it.
        let (x, y) = (x.round(), y.round());
        let is_new = self.at.replace((x, y)) != (x, y);
        match session::kind() {
            Kind::X11 | Kind::Bare => window.move_(x as i32, y as i32),
            Kind::Layers => {
                let (width, height) = window.size_request();
                let frame = Frame { x, y, width: width.into(), height: height.into() };
                let monitor = layer::put(&window, frame, self.monitor.borrow().as_ref());
                self.monitor.replace(monitor);
            }
            Kind::Shell if is_new => gnome::put(&self.title, (x, y)),
            Kind::Shell => {}
        }
    }

    pub fn when_told(&self, then: impl Fn(Told) + 'static) {
        self.hears.replace(Some(Box::new(then)));
    }

    fn tell(&self, what: Told) {
        if let Some(hears) = &*self.hears.borrow() {
            hears(what);
        }
    }
}

fn find(title: &str) -> Option<Rc<Spot>> {
    ALL.with_borrow(|all| all.iter().filter_map(Weak::upgrade).find(|spot| spot.title == title))
}

/// The person has moved it.
pub fn moved(title: &str, at: (f64, f64)) {
    if let Some(spot) = find(title) {
        spot.at.set(at);
        spot.tell(Told::Moved);
    }
}

pub fn dropped(title: &str) {
    if let Some(spot) = find(title) {
        spot.tell(Told::Dropped);
    }
}

/// For an extension that has just begun.
pub fn put_all_again() {
    let all: Vec<_> = ALL.with_borrow(|all| all.iter().filter_map(Weak::upgrade).collect());
    for spot in all {
        gnome::put(&spot.title, spot.at.get());
    }
}

thread_local! {
    /// For the windows that are not from here.
    static OTHERS: RefCell<Vec<Rc<Spot>>> = const { RefCell::new(Vec::new()) };
}

/// Makes a window of the app one that stays above the others and can be [`put`] somewhere. Before it is shown.
pub fn float(window: &impl IsA<gtk::Window>, takes_keys: bool) {
    let window = window.upcast_ref();
    if !is_ours_to_put() {
        return;
    }
    let spot = Spot::new(window);
    // It has no edge to pull at anyway. Otherwise it would get the size that GTK finds best, see `resize`.
    window.set_resizable(true);
    if session::kind() == Kind::Layers && takes_keys {
        layer::set_keys(window, Keys::OnDemand);
    }
    OTHERS.with_borrow_mut(|all| {
        all.retain(|spot| spot.window.upgrade().is_some());
        all.push(spot);
    });
}

/// Gives a window that was made with [`float`] a size. It does not get smaller by itself.
pub fn resize(window: &impl IsA<gtk::Window>, width: i32, height: i32) {
    let window = window.upcast_ref();
    window.set_size_request(width, height);
    window.resize(width, height);
    window.check_resize();
}

/// For a window that did not get the keyboard when it was shown. From now on it has that for as long as it is there.
pub fn insist(window: &impl IsA<gtk::Window>) {
    if session::kind() == Kind::Layers {
        layer::set_keys(window.upcast_ref(), Keys::Always);
    }
}

/// Whether windows only go somewhere in the way of this file, and not as they do for an app otherwise.
pub fn is_ours_to_put() -> bool {
    matches!(session::kind(), Kind::Layers | Kind::Shell)
}

pub fn put(window: &impl IsA<gtk::Window>, x: f64, y: f64) {
    let window = window.upcast_ref();
    let spot =
        OTHERS.with_borrow(|all| all.iter().find(|spot| spot.window.upgrade().as_ref() == Some(window)).cloned());
    if let Some(spot) = spot {
        spot.put(x, y);
    }
}
