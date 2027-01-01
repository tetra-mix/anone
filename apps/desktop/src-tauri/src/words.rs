//! The models that the person may want: one that finds the words, of which there is never more than one here, and one that tells
//! what a text means, by which a mascot remembers. What there is to get, getting it, and putting it to use.

use anone_mind::model::{Model, NoModel};
use anone_voice::{FetchError, Helper, OFFERS, Offer, READER, Rank, Shelf};
use serde::Serialize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tauri::{AppHandle, Emitter, Manager, async_runtime::JoinHandle};

use crate::log;

/// How much has to come in before the window hears of it.
const STEP: u64 = 4 << 20;

#[derive(Default)]
pub struct Words(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    /// Ready to be started. It takes up no room before there is something to say.
    helper: Option<(&'static str, Helper)>,
    reader: Option<Helper>,
    getting: Option<Getting>,
    failed: Option<(&'static str, &'static str)>,
}

struct Getting {
    id: &'static str,
    has: u64,
    task: JoinHandle<()>,
}

/// An offer, as the window shows it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    id: &'static str,
    name: &'static str,
    made_by: &'static str,
    page: &'static str,
    terms: &'static str,
    terms_page: &'static str,
    bytes: u64,
    needs_mb: u32,
    /// It is for remembering, and not for words.
    reads: bool,
    in_use: bool,
    /// How much of it is here, while it is coming.
    getting: Option<u64>,
    failed: Option<&'static str>,
}

fn inner(handle: &AppHandle) -> MutexGuard<'_, Inner> {
    handle.state::<Words>().inner().0.lock().unwrap_or_else(PoisonError::into_inner)
}

fn shelf(handle: &AppHandle) -> Option<Shelf> {
    Some(Shelf::new(handle.path().app_local_data_dir().ok()?.join("models")))
}

fn all() -> impl Iterator<Item = &'static Offer> {
    OFFERS.iter().chain([&READER])
}

fn reads(offer: &Offer) -> bool {
    offer.id == READER.id
}

fn offer(id: &str) -> Option<&'static Offer> {
    all().find(|offer| offer.id == id)
}

/// All that there is to get. Empty if this app was built without the part that runs them.
pub fn offers(handle: &AppHandle) -> Vec<Shown> {
    if !cfg!(feature = "llama") {
        return vec![];
    }
    let now = inner(handle);
    let show = |offer: &Offer| Shown {
        id: offer.id,
        name: offer.name,
        made_by: offer.made_by,
        page: offer.page,
        terms: offer.terms,
        terms_page: offer.terms_page,
        bytes: offer.bytes,
        needs_mb: offer.needs_mb,
        reads: reads(offer),
        in_use: if reads(offer) {
            now.reader.is_some()
        } else {
            now.helper.as_ref().is_some_and(|(id, _)| *id == offer.id)
        },
        getting: now.getting.as_ref().filter(|getting| getting.id == offer.id).map(|getting| getting.has),
        failed: now.failed.filter(|(id, _)| *id == offer.id).map(|(_, why)| why),
    };
    all().map(show).collect()
}

fn changed(handle: &AppHandle) {
    let _ = handle.emit("offers", offers(handle));
}

/// Puts to use what is here already.
pub fn start(handle: &AppHandle) {
    if !cfg!(feature = "llama") {
        return;
    }
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let Some(shelf) = shelf(&handle) else { return };
        for offer in OFFERS {
            if let Some(file) = shelf.open(offer).await {
                put_to_use(&handle, offer, &file);
                break;
            }
        }
        if let Some(file) = shelf.open(&READER).await {
            put_to_use(&handle, &READER, &file);
        }
    });
}

fn put_to_use(handle: &AppHandle, offer: &Offer, file: &std::path::Path) {
    let helper = if reads(offer) { Helper::reader(file) } else { Helper::new(file) };
    let helper = helper.inspect_err(|error| log::note(&format!("the model does not start: {error}"))).ok();
    // The one before ends outside of the lock: it is a process, and may take a moment.
    let before = {
        let mut now = inner(handle);
        if reads(offer) {
            std::mem::replace(&mut now.reader, helper)
        } else {
            std::mem::replace(&mut now.helper, helper.map(|helper| (offer.id, helper))).map(|(_, helper)| helper)
        }
    };
    drop(before);
    changed(handle);
}

/// The person has read what it is, and wants it. Any other one for the same goes once this one is here.
pub fn get(handle: &AppHandle, id: &str) -> bool {
    let (Some(offer), true) = (offer(id), cfg!(feature = "llama")) else { return false };
    let mut now = inner(handle);
    if now.getting.is_some() {
        return false;
    }
    now.failed = None;
    let app = handle.clone();
    // It cannot finish before it is noted here, because it needs the lock for that.
    let task = tauri::async_runtime::spawn(async move {
        let got = fetch(&app, offer).await;
        let why = match got {
            Ok(()) => None,
            Err(FetchError::Disk(_)) => Some("DISK"),
            Err(FetchError::Line(_)) => Some("OFFLINE"),
            Err(FetchError::Gone | FetchError::Wrong) => Some("GONE"),
        };
        {
            let mut now = inner(&app);
            now.getting = None;
            now.failed = why.map(|why| (offer.id, why));
        }
        changed(&app);
    });
    now.getting = Some(Getting { id: offer.id, has: 0, task });
    drop(now);
    changed(handle);
    true
}

async fn fetch(handle: &AppHandle, offer: &'static Offer) -> Result<(), FetchError> {
    let Some(shelf) = shelf(handle) else { return Err(std::io::Error::from(std::io::ErrorKind::NotFound).into()) };
    let mut told = 0;
    let progress = |has: u64| {
        if let Some(getting) = &mut inner(handle).getting {
            getting.has = has;
        }
        if has >= told + STEP || has < told {
            told = has;
            changed(handle);
        }
    };
    let file = shelf.fetch(&reqwest::Client::new(), offer, progress).await?;
    put_to_use(handle, offer, &file);
    for other in all().filter(|other| other.id != offer.id && reads(other) == reads(offer)) {
        shelf.remove(other).await?;
    }
    Ok(())
}

/// Stops getting it. What is here stays, and the next time it goes on from there.
pub fn stop(handle: &AppHandle) {
    if let Some(getting) = inner(handle).getting.take() {
        getting.task.abort();
    }
    changed(handle);
}

/// Does without it from now on, and for words, without any. Frees the disk, too.
pub async fn remove(handle: &AppHandle, id: &str) -> bool {
    let Some(offer) = offer(id) else { return false };
    let same = || all().filter(|other| reads(other) == reads(offer));
    let is_coming = inner(handle).getting.as_ref().is_some_and(|getting| same().any(|other| other.id == getting.id));
    if is_coming {
        stop(handle);
    }
    let before = {
        let mut now = inner(handle);
        if reads(offer) { now.reader.take() } else { now.helper.take().map(|(_, helper)| helper) }
    };
    drop(before);
    let mut is_gone = true;
    if let Some(shelf) = shelf(handle) {
        for offer in same() {
            is_gone &= shelf.remove(offer).await.is_ok();
        }
    }
    changed(handle);
    is_gone
}

/// The model that can tell what a text from a window is about. None without one, and then such a text is not read at all.
pub fn reader(handle: &AppHandle) -> Option<Box<dyn Model>> {
    inner(handle).helper.as_ref().map(|(_, helper)| Box::new(helper.line(Rank::Chat)) as _)
}

/// Whoever finds the words at this moment.
pub fn voice(handle: &AppHandle) -> Arc<dyn Fn() -> Box<dyn Model> + Send + Sync> {
    let handle = handle.clone();
    Arc::new(move || match &inner(&handle).helper {
        Some((_, helper)) => Box::new(helper.line(Rank::Chat)),
        None => Box::new(NoModel),
    })
}

/// The model that can tell what a text means, with its name.
pub fn meanings(handle: &AppHandle) -> Option<(&'static str, Box<dyn Model>)> {
    inner(handle).reader.as_ref().map(|helper| (READER.id, Box::new(helper.line(Rank::Chat)) as _))
}
