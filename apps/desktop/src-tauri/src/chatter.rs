//! How much the own mascot talks by itself, and until when its person wants it to be quiet. That is kept on this PC only.

#![allow(dead_code)] // The head does not ask for all of this yet.

use anone_head::Chattiness;
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, PoisonError};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::{App, log, stage};

/// It is for the mascot of whoever has signed in. The next one in this profile starts out as they all do.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Saved {
    mascot: Uuid,
    chattiness: Chattiness,
    /// In Unix milliseconds.
    quiet_until: i64,
}

/// What was last read or written. Someone asks for it all the time.
#[derive(Default)]
pub struct Chatter(Mutex<Option<Saved>>);

const FILE: &str = "chatter";

fn now(handle: &AppHandle) -> Option<Saved> {
    let mascot = handle.state::<App>().any_mascot()?;
    let chatter = handle.state::<Chatter>();
    let mut known = chatter.0.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(saved) = known.filter(|saved| saved.mascot == mascot) {
        return Some(saved);
    }
    let read = || serde_json::from_slice(&std::fs::read(stage::config_file(handle, FILE)?).ok()?).ok();
    let saved = read().filter(|saved: &Saved| saved.mascot == mascot).unwrap_or(Saved { mascot, ..Saved::default() });
    *known = Some(saved);
    Some(saved)
}

fn change(handle: &AppHandle, change: impl FnOnce(&mut Saved)) -> bool {
    let (Some(mut saved), Some(file)) = (now(handle), stage::config_file(handle, FILE)) else { return false };
    change(&mut saved);
    // It counts from now on, even if it could not be written down.
    *handle.state::<Chatter>().0.lock().unwrap_or_else(PoisonError::into_inner) = Some(saved);
    let written = stage::write_config(&file, &saved);
    written.inspect_err(|error| log::note(&format!("how much it talks was not saved: {error}"))).is_ok()
}

pub fn chattiness(handle: &AppHandle) -> Chattiness {
    now(handle).map(|saved| saved.chattiness).unwrap_or_default()
}

/// False: nobody lives here, or it could not be written down.
pub fn choose(handle: &AppHandle, chattiness: Chattiness) -> bool {
    change(handle, |saved| saved.chattiness = chattiness)
}

/// Until when it is to be quiet, in Unix milliseconds. That may be over.
pub fn quiet_until(handle: &AppHandle) -> i64 {
    now(handle).map_or(0, |saved| saved.quiet_until)
}

pub fn set_quiet_until(handle: &AppHandle, until: i64) {
    change(handle, |saved| saved.quiet_until = until);
}
