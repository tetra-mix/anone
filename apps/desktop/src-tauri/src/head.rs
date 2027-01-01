//! Connects the head of the own mascot with the rest of the app: its memory, its body on the screen, and whoever finds its
//! words.

use anone_core::{Engine, Says, types::Errand};
use anone_head::{Head, Home, Pace};
use anone_mind::{Error, Store};
use chrono::Timelike;
use std::sync::Arc;
use tauri::AppHandle;
use uuid::Uuid;

use crate::{diary, log, stage, words};

struct Here(AppHandle);

impl Home for Here {
    fn memory<T>(&self, action: impl FnOnce(&mut Store) -> Result<T, Error>) -> Option<T> {
        diary::with(&self.0, action).unwrap_or_else(|error| {
            log::note(&format!("the memory failed: {error}"));
            None
        })
    }

    fn show(&self, mascot: Uuid, says: Says) {
        stage::set_says(&self.0, mascot, says);
    }

    fn errand(&self, errand: Option<Errand>) {
        stage::set_errand(&self.0, errand);
    }

    fn hour(&self) -> u8 {
        chrono::Local::now().hour() as u8
    }

    fn changed(&self) {
        diary::changed(&self.0);
    }
}

/// Call it within the runtime.
pub fn start(app: &AppHandle, engine: Arc<Engine>) -> Head {
    stage::set_errand(app, None);
    Head::start(engine, Here(app.clone()), words::voice(app), Pace::default())
}
