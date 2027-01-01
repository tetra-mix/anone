//! Which of the ways to be on a Linux desktop it is.

use super::{gnome, idle, layer};
use gtk::{gdk, prelude::*};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An app puts its windows where it wants. Also where Wayland runs apps that are made for X11.
    X11,
    /// Wayland with layers for windows that are not like those of other apps. See layer.rs.
    Layers,
    /// GNOME, with the extension that puts the windows of anone where they want to be. See gnome.rs.
    Shell,
    /// Wayland with neither. There the windows are wherever the desktop puts them.
    Bare,
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

pub fn is_gnome() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|names| names.split(':').any(|name| name == "GNOME"))
}

/// Chooses between Wayland and X11. Call it before GTK runs, and before there are other threads.
pub fn prepare() {
    if !is_wayland() {
        return;
    }
    if is_gnome() {
        gnome::renew();
    }
    // An AppImage sets it for everyone. Otherwise someone wants it that way.
    if std::env::var_os("APPIMAGE").is_some() {
        // SAFETY: there are no other threads yet.
        unsafe { std::env::remove_var("GDK_BACKEND") };
    } else if std::env::var_os("GDK_BACKEND").is_some() {
        return;
    }
    let is_at_home = if is_gnome() { gnome::is_there() } else { layer::is_installed() && idle::has_layers() };
    gdk::set_allowed_backends(if is_at_home { "wayland,x11" } else { "x11,wayland" });
}

/// Once GTK runs. Other threads may ask too, after the first window was made.
pub fn kind() -> Kind {
    static KIND: OnceLock<Kind> = OnceLock::new();
    if !gtk::is_initialized_main_thread() {
        return KIND.get().copied().unwrap_or(Kind::X11);
    }
    let look = || match gdk::Display::default() {
        Some(display) if !display.backend().is_wayland() => Kind::X11,
        _ if is_gnome() => {
            if gnome::is_there() {
                Kind::Shell
            } else {
                Kind::Bare
            }
        }
        _ if layer::is_supported() => Kind::Layers,
        _ => Kind::Bare,
    };
    *KIND.get_or_init(look)
}
