//! How the own mascot talks, which its person chooses. That is kept on this PC only, like its head.

use anone_voice::Manner;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::{App, log, stage};

/// How the mascot of whoever has signed in is to talk. The next one in this profile starts out as they all do.
#[derive(Serialize, Deserialize)]
struct Chosen {
    mascot: Uuid,
    manner: Manner,
}

/// A way to talk, as the window shows it.
#[derive(Serialize)]
pub struct Shown {
    id: Manner,
    sample: String,
    chosen: bool,
}

const FILE: &str = "manner";

pub fn now(handle: &AppHandle) -> Manner {
    let read = || serde_json::from_slice(&std::fs::read(stage::config_file(handle, FILE)?).ok()?).ok();
    let mine = handle.state::<App>().any_mascot();
    read().filter(|chosen: &Chosen| Some(chosen.mascot) == mine).map(|chosen| chosen.manner).unwrap_or_default()
}

pub fn all(handle: &AppHandle) -> Vec<Shown> {
    let now = now(handle);
    Manner::ALL.into_iter().map(|id| Shown { id, sample: id.sample(), chosen: id == now }).collect()
}

/// From the next line on. False: nobody is here, or it could not be written down.
pub fn choose(handle: &AppHandle, manner: Manner) -> bool {
    let (Some(mascot), Some(file)) = (handle.state::<App>().any_mascot(), stage::config_file(handle, FILE)) else {
        return false;
    };
    let written = stage::write_config(&file, &Chosen { mascot, manner });
    written.inspect_err(|error| log::note(&format!("how it talks was not saved: {error}"))).is_ok()
}
