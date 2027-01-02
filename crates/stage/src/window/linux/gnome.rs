//! GNOME has no layers, and lets nobody but itself put a window somewhere. So an extension of it does that for anone, and tells
//! where the other windows are. It is in crates/stage/gnome.

use super::{bus, desk, spot};
use gtk::{
    gio::{self, prelude::*},
    glib,
};
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

const SHELL: bus::Place = bus::Place {
    name: "dev.tetra_mix.anone.Shell",
    path: "/dev/tetra_mix/anone/Shell",
    interface: "dev.tetra_mix.anone.Shell",
};

/// What the person does with the mouse and the keyboard, as of a moment ago.
#[derive(Clone, Copy)]
struct Hand {
    at: (f64, f64),
    rests: Duration,
    told: Instant,
}

thread_local! {
    static HAND: Cell<Option<Hand>> = const { Cell::new(None) };
    static IS_ASKING: Cell<bool> = const { Cell::new(false) };
    /// What listens for as long as it is kept.
    static EARS: RefCell<Option<Ears>> = const { RefCell::new(None) };
}

struct Ears {
    _signals: gio::SignalSubscription,
    watch: Option<gio::WatcherId>,
}

/// Whether the extension runs. It may be asked before GTK runs.
pub fn is_there() -> bool {
    bus::session().is_ok_and(|bus| bus::owner(&bus, SHELL.name).is_some())
}

/// Only once. The extension tells from then on.
pub fn start() {
    if EARS.with_borrow(Option::is_some) {
        return;
    }
    let Ok(bus) = bus::session() else { return };
    let none = gio::DBusSignalFlags::NONE;
    let signals = bus.subscribe_to_signal(
        Some(SHELL.name),
        Some(SHELL.interface),
        None,
        Some(SHELL.path),
        None,
        none,
        |signal| match signal.signal_name {
            "Desk" => desk::tell(&signal.parameters.get::<(String,)>().unwrap_or_default().0),
            "Moved" => {
                if let Some((title, x, y)) = signal.parameters.get::<(String, i32, i32)>() {
                    spot::moved(&title, (x.into(), y.into()));
                }
            }
            "Dropped" => spot::dropped(&signal.parameters.get::<(String,)>().unwrap_or_default().0),
            _ => {}
        },
    );
    EARS.set(Some(Ears { _signals: signals, watch: None }));
    // GNOME stops its extensions while the screen is locked, and the extension knows nothing afterwards.
    let appeared = |bus: gio::DBusConnection, _: &str, _: &str| {
        bus::send(&bus, SHELL, "Begin", &().to_variant(), |_| {});
        spot::put_all_again();
    };
    let gone = |_: gio::DBusConnection, _: &str| {
        desk::forget();
        HAND.set(None);
    };
    let flags = gio::BusNameWatcherFlags::NONE;
    let watch = gio::bus_watch_name_on_connection(&bus, SHELL.name, flags, appeared, gone);
    EARS.with_borrow_mut(|ears| ears.as_mut().expect("it was just put there").watch = Some(watch));
}

pub fn stop() {
    if let Some(watch) = EARS.take().and_then(|ears| ears.watch) {
        gio::bus_unwatch_name(watch);
    }
}

pub fn put(title: &str, (x, y): (f64, f64)) {
    if let Ok(bus) = bus::session() {
        bus::send(&bus, SHELL, "Move", &(title, x.round() as i32, y.round() as i32).to_variant(), |_| {});
    }
}

/// Gets the last answer and asks for the next one, so that nobody waits.
fn hand() -> Option<Hand> {
    /// Nobody has asked for so long that it says nothing any more.
    const STALE: Duration = Duration::from_secs(6);
    if !IS_ASKING.replace(true) {
        match bus::session() {
            Ok(bus) => bus::send(&bus, SHELL, "Look", &().to_variant(), |answer| {
                IS_ASKING.set(false);
                let answer = answer.and_then(|answer| answer.get::<(i32, i32, u32)>());
                HAND.set(answer.map(|(x, y, rests)| Hand {
                    at: (x.into(), y.into()),
                    rests: Duration::from_millis(rests.into()),
                    told: Instant::now(),
                }));
            }),
            Err(_) => IS_ASKING.set(false),
        }
    }
    HAND.get().filter(|hand| hand.told.elapsed() < STALE)
}

pub fn pointer() -> Option<(f64, f64)> {
    hand().map(|hand| hand.at)
}

pub fn idle() -> Option<Duration> {
    hand().map(|hand| hand.rests + hand.told.elapsed())
}

/// Where extensions of one person are.
fn folder() -> std::path::PathBuf {
    glib::user_data_dir().join("gnome-shell/extensions").join(ID)
}

/// The same as in metadata.json.
const ID: &str = "anone@tetra-mix.dev";

/// GNOME runs an extension only in the versions that it names, and has no way to say "and all after". So this names them, as the
/// extension itself finds out whether it can work. 46 is the first that it was tried in.
const VERSIONS: std::ops::RangeInclusive<u32> = 46..=99;

fn files() -> [(&'static str, String); 2] {
    let mut metadata: serde_json::Value =
        serde_json::from_str(include_str!("../../../gnome/metadata.json")).expect("it is JSON");
    metadata["shell-version"] = VERSIONS.map(|version| version.to_string()).collect();
    [("metadata.json", metadata.to_string()), ("extension.js", include_str!("../../../gnome/extension.js").into())]
}

/// Whether it is there in the version of this app. GNOME finds it when the person signs in the next time.
pub fn is_installed() -> bool {
    files().iter().all(|(name, text)| std::fs::read_to_string(folder().join(name)).is_ok_and(|there| there == *text))
}

fn write() -> std::io::Result<()> {
    files().iter().try_for_each(|(name, text)| std::fs::write(folder().join(name), text))
}

/// An extension from an older version of the app gives way to the one in this. GNOME takes it when the person signs in next.
pub fn renew() {
    if folder().join("extension.js").exists() && !is_installed() {
        let _ = write();
    }
}

/// Puts the extension where GNOME looks for it, and switches it on.
pub fn install() -> Result<(), String> {
    std::fs::create_dir_all(folder()).and_then(|()| write()).map_err(|error| error.to_string())?;
    // GNOME does not switch on what it has not seen yet. So that goes where it keeps what is on.
    let settings = gio::SettingsSchemaSource::default()
        .and_then(|source| source.lookup("org.gnome.shell", true))
        .map(|_| gio::Settings::new("org.gnome.shell"))
        .ok_or("GNOME has no settings here")?;
    let without = |key: &str| -> Vec<String> {
        settings.strv(key).iter().map(|id| id.to_string()).filter(|id| id != ID).collect()
    };
    let mut on = without("enabled-extensions");
    on.push(ID.into());
    settings.set_strv("disabled-extensions", without("disabled-extensions")).map_err(|error| error.to_string())?;
    settings.set_strv("enabled-extensions", on).map_err(|error| error.to_string())?;
    gio::Settings::sync();
    Ok(())
}
