//! Calls over D-Bus, which GTK brings along.

use gtk::{
    gio::{self, prelude::*},
    glib::{self, Variant},
};

/// Whom to call.
#[derive(Clone, Copy)]
pub struct Place {
    pub name: &'static str,
    pub path: &'static str,
    pub interface: &'static str,
}

const BUS: Place =
    Place { name: "org.freedesktop.DBus", path: "/org/freedesktop/DBus", interface: "org.freedesktop.DBus" };
/// In milliseconds. Someone waits for it.
const ANSWERS: i32 = 1000;

pub fn session() -> Result<gio::DBusConnection, glib::Error> {
    gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
}

pub fn call(bus: &gio::DBusConnection, to: Place, method: &str, with: &Variant) -> Result<Variant, glib::Error> {
    let none = gio::DBusCallFlags::NO_AUTO_START;
    let (name, cancel) = (Some(to.name), gio::Cancellable::NONE);
    bus.call_sync(name, to.path, to.interface, method, Some(with), None, none, ANSWERS, cancel)
}

/// Does not wait. `then` gets the answer on this thread, if there is one.
pub fn send(
    bus: &gio::DBusConnection,
    to: Place,
    method: &str,
    with: &Variant,
    then: impl FnOnce(Option<Variant>) + 'static,
) {
    let none = gio::DBusCallFlags::NO_AUTO_START;
    let (name, cancel) = (Some(to.name), gio::Cancellable::NONE);
    bus.call(name, to.path, to.interface, method, Some(with), None, none, ANSWERS, cancel, |answer| then(answer.ok()));
}

/// Who has a name right now. None: nobody.
pub fn owner(bus: &gio::DBusConnection, name: &str) -> Option<String> {
    call(bus, BUS, "GetNameOwner", &(name,).to_variant()).ok()?.get::<(String,)>().map(|owner| owner.0)
}
