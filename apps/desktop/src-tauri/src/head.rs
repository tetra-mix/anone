//! Connects the head of the own mascot with the rest of the app: its memory, its body on the screen, and whoever finds its
//! words.

use anone_core::{Engine, Says, types::Errand};
use anone_head::{Asked, Chattiness, Head, Home, Pace, Person};
use anone_mind::{BOOK, Error, MAGNIFIER, Store, model::Model};
use anone_stage::Without;
use anone_voice::Manner;
use chrono::Timelike;
use std::sync::Arc;
use tauri::AppHandle;
use uuid::Uuid;

use crate::{chatter, chatter::Quiet, diary, log, manner, outings, stage, watch, words};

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

    fn manner(&self) -> Manner {
        manner::now(&self.0)
    }

    fn changed(&self) {
        unpack(&self.0);
        diary::changed(&self.0);
    }

    fn chattiness(&self) -> Chattiness {
        chatter::chattiness(&self.0)
    }

    fn person(&self) -> Option<Person> {
        stage::person(&self.0)
    }

    fn asked_for(&self, asked: Asked) {
        let quiet = match asked {
            Asked::Quiet => Some(Quiet::Hour),
            Asked::QuietToday => Some(Quiet::Today),
            Asked::Talk => None,
        };
        chatter::hush(&self.0, quiet);
    }

    fn reader(&self) -> Option<(&'static str, Box<dyn Model>)> {
        words::meanings(&self.0)
    }

    fn finds_replies(&self) -> bool {
        words::finds_replies(&self.0)
    }

    fn goes_by_itself(&self) -> bool {
        outings::by_itself(&self.0)
    }

    fn can_observe(&self) -> bool {
        watch::is_curious(&self.0)
    }

    fn observe(&self) -> bool {
        watch::begin(&self.0)
    }
}

/// How many times as fast its days go by. To try things out, so a release does not have it.
pub fn haste() -> u32 {
    let asked = std::env::var("ANONE_PACE").ok().filter(|_| cfg!(debug_assertions));
    asked.and_then(|pace| pace.parse().ok()).unwrap_or(1).clamp(1, 100)
}

fn pace() -> Pace {
    let pace = Pace::default();
    Pace { thinks: pace.thinks / haste(), pauses: pace.pauses / haste(), haste: haste(), ..pace }
}

/// What it has come by to play with is there from now on.
fn unpack(app: &AppHandle) {
    let Ok(Some(has)) = diary::with(app, |store| store.things()) else { return };
    stage::set_without(app, Without { book: !has.contains_key(BOOK), magnifier: !has.contains_key(MAGNIFIER) });
}

/// Call it within the runtime.
pub fn start(app: &AppHandle, engine: Arc<Engine>) -> Head {
    stage::set_errand(app, None);
    unpack(app);
    Head::start(engine, Here(app.clone()), words::voice(app), pace())
}
