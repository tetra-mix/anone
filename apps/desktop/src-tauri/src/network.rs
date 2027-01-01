//! Whether friends may learn the address of this PC. Only this PC knows what the person has chosen.

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
use tauri::AppHandle;

use crate::{log, stage};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    relay_only: bool,
}

pub fn relay_only(app: &AppHandle) -> bool {
    stage::config_file(app, "network").is_none_or(|file| read(&file))
}

/// Friends only learn it when the person has chosen so. If it cannot be read what they chose, nothing gets out that should not.
fn read(file: &Path) -> bool {
    let saved = fs::read(file).ok().and_then(|saved| serde_json::from_slice(&saved).ok());
    saved.is_none_or(|saved: Saved| saved.relay_only)
}

pub fn save(app: &AppHandle, relay_only: bool) -> Result<(), &'static str> {
    let file = stage::config_file(app, "network").ok_or("DISK")?;
    stage::write_config(&file, &Saved { relay_only }).map_err(|error| {
        log::note(&format!("how to connect was not saved: {error}"));
        "DISK"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_who_wants_it_shows_the_address() {
        let folder = std::env::temp_dir().join(format!("anone-network-{}", std::process::id()));
        let file = folder.join("network.json");
        assert!(read(&file), "nobody has chosen yet");
        for relay_only in [true, false] {
            stage::write_config(&file, &Saved { relay_only }).unwrap();
            assert_eq!(read(&file), relay_only);
        }
        fs::write(&file, "{").unwrap();
        assert!(read(&file));
        fs::remove_dir_all(folder).unwrap();
    }
}
