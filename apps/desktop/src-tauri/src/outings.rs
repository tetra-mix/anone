//! Whether the own mascot visits friends when it feels like it. Otherwise it goes only where its person sends it. Only this PC knows.

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::{log, stage};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    by_itself: bool,
}

/// It does until the person says otherwise.
pub fn by_itself(app: &AppHandle) -> bool {
    let read = || serde_json::from_slice::<Saved>(&std::fs::read(stage::config_file(app, "outings")?).ok()?).ok();
    read().is_none_or(|saved| saved.by_itself)
}

pub fn save(app: &AppHandle, by_itself: bool) -> Result<(), &'static str> {
    let file = stage::config_file(app, "outings").ok_or("DISK")?;
    stage::write_config(&file, &Saved { by_itself }).map_err(|error| {
        log::note(&format!("whether it goes out by itself was not saved: {error}"));
        "DISK"
    })
}
