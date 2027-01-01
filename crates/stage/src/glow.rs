//! A band of light around the window of another app, so that the person knows which one the mascot is about to look at. It takes no
//! clicks, and the app behind it knows nothing of it.

#[cfg_attr(target_os = "linux", path = "glow/linux.rs")]
#[cfg_attr(target_os = "macos", path = "glow/macos.rs")]
#[cfg_attr(target_os = "windows", path = "glow/windows.rs")]
mod system;

pub use system::Glow;

/// In logical pixels.
const BAND: f64 = 5.0;
#[cfg_attr(target_os = "windows", allow(dead_code, reason = "a region has no smooth corners"))]
const ROUND: f64 = 12.0;
