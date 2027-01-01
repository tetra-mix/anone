//! Connects the head of the own mascot with the rest of the app: its memory, its body on the screen, and the model that finds its
//! words.

use anone_core::{Engine, Says, types::Errand};
use anone_head::{Head, Home, Pace, Voice};
use anone_mind::{
    Error, Store,
    model::{Model, NoModel},
};
use anone_voice::{Helper, OFFERS, Rank, Shelf};
use chrono::Timelike;
use std::sync::{Arc, Mutex, PoisonError};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::{diary, log, stage};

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
    Head::start(engine, Here(app.clone()), voice(app), Pace::default())
}

/// The model that the person has put on this PC, if any. It starts when there is something to say, and not before.
fn voice(app: &AppHandle) -> Voice {
    let helper: Arc<Mutex<Option<Helper>>> = Arc::default();
    if cfg!(feature = "llama")
        && let Ok(folder) = app.path().app_local_data_dir()
    {
        let (shelf, found) = (Shelf::new(folder.join("models")), helper.clone());
        tauri::async_runtime::spawn(async move {
            for offer in OFFERS {
                if let Some(file) = shelf.open(offer).await {
                    match Helper::new(&file) {
                        Ok(helper) => *found.lock().unwrap_or_else(PoisonError::into_inner) = Some(helper),
                        Err(error) => log::note(&format!("the model does not start: {error}")),
                    }
                    return;
                }
            }
        });
    }
    Arc::new(move || -> Box<dyn Model> {
        match &*helper.lock().unwrap_or_else(PoisonError::into_inner) {
            Some(helper) => Box::new(helper.line(Rank::Chat)),
            None => Box::new(NoModel),
        }
    })
}
