//! Whether friends may learn the address of this PC. Only this PC knows what the person has chosen.

use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};
use tauri::AppHandle;

use crate::{log, stage};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    relay_only: bool,
}

pub fn relay_only(app: &AppHandle) -> bool {
    stage::config_file(app, "network").is_some_and(|file| read(&file))
}

/// Until the person chooses, the PCs connect directly. If it cannot be read what that was, nothing gets out that should not.
fn read(file: &Path) -> bool {
    match fs::read(file) {
        Ok(saved) => serde_json::from_slice(&saved).map_or(true, |saved: Saved| saved.relay_only),
        Err(error) => error.kind() != io::ErrorKind::NotFound,
    }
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
    fn what_cannot_be_read_hides_the_address() {
        let folder = std::env::temp_dir().join(format!("anone-network-{}", std::process::id()));
        let file = folder.join("network.json");
        assert!(!read(&file));
        for relay_only in [true, false] {
            stage::write_config(&file, &Saved { relay_only }).unwrap();
            assert_eq!(read(&file), relay_only);
        }
        fs::write(&file, "{").unwrap();
        assert!(read(&file));
        fs::remove_dir_all(folder).unwrap();
    }
}
