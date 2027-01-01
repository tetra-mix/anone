//! KDE tells where windows are to scripts that run in its window manager. One of them passes it on.

use super::{bus, desk};
use gtk::{
    gio::{self, prelude::*},
    glib,
};
use std::{cell::Cell, path::PathBuf};

const SCRIPT: &str = include_str!("kwin.js");
const NAME: &str = "anone";
const KWIN: bus::Place = bus::Place { name: "org.kde.KWin", path: "/Scripting", interface: "org.kde.kwin.Scripting" };
const DESK: &str = r#"<node><interface name="dev.tetra_mix.anone.Desk">
    <method name="Tell"><arg type="s" direction="in"/></method>
    <method name="Point"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
</interface></node>"#;

thread_local! {
    static HAS_BEGUN: Cell<bool> = const { Cell::new(false) };
    static IS_READ: Cell<bool> = const { Cell::new(false) };
    static POINTER: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
}

/// Where the mouse last was, on the desktop.
pub fn pointer() -> Option<(f64, f64)> {
    POINTER.get()
}

/// Only once. KWin tells from then on.
pub fn start() {
    if !HAS_BEGUN.replace(true)
        && let Err(error) = begin()
    {
        eprintln!("nobody tells where windows are: {error}");
    }
}

fn begin() -> Result<(), glib::Error> {
    let bus = bus::session()?;
    let Some(kwin) = bus::owner(&bus, KWIN.name) else { return Ok(()) };
    let node = gio::DBusNodeInfo::for_xml(DESK)?;
    let interface = node.lookup_interface("dev.tetra_mix.anone.Desk").expect("it is in there");
    bus.register_object("/desk", &interface)
        .method_call(move |_, sender, _, _, method, arguments, call| {
            call.return_value(None);
            // Nobody else has a say in it.
            if sender != Some(kwin.as_str()) {
                return;
            }
            match method {
                "Tell" => {
                    desk::tell(&arguments.get::<(String,)>().unwrap_or_default().0);
                    // KWin has read it some time after it was asked to.
                    if let Some(file) = script_file().filter(|_| !IS_READ.replace(true)) {
                        let _ = std::fs::remove_file(file);
                    }
                }
                _ => POINTER.set(arguments.get::<(i32, i32)>().map(|(x, y)| (x.into(), y.into()))),
            }
        })
        .build()?;
    let (Some(service), Some(file)) = (bus.unique_name(), script_file()) else { return Ok(()) };
    let script = SCRIPT.replace("@service@", &service).replace("@pid@", &std::process::id().to_string());
    if let Err(error) = std::fs::write(&file, script) {
        eprintln!("the script for KWin is not written: {error}");
        return Ok(());
    }
    let name = plugin();
    bus::call(&bus, KWIN, "loadScript", &(file.to_string_lossy().as_ref(), name.as_str()).to_variant())?;
    bus::call(&bus, KWIN, "start", &().to_variant())?;
    Ok(())
}

/// Two of them may run, for two people.
fn plugin() -> String {
    format!("{NAME}-{}", std::process::id())
}

fn script_file() -> Option<PathBuf> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(PathBuf::from(folder).join(format!("{}.js", plugin())))
}

/// Before the app ends.
pub fn stop() {
    if HAS_BEGUN.replace(false)
        && let Ok(bus) = bus::session()
    {
        let _ = bus::call(&bus, KWIN, "unloadScript", &(plugin().as_str(),).to_variant());
    }
}
