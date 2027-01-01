//! The models that the person can get: what there is, getting it, and putting it to use. One finds the words, and there is never more
//! than one of those here. Another one tells what is on a picture, for watch.rs.

use anone_mind::model::{Model, NoModel};
use anone_sense::{Clip, system};
use anone_voice::{FetchError, Helper, OFFERS, Offer, PICTURES, Rank, Shelf};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tauri::{AppHandle, Emitter, Manager, async_runtime::JoinHandle};

use crate::{log, watch};

/// How much has to come in before the window hears of it.
const STEP: u64 = 4 << 20;

#[derive(Default)]
pub struct Words(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    /// Ready to be started. It takes up no room before there is something to say.
    helper: Option<(&'static str, Helper)>,
    /// The file of the one for pictures, if it is here.
    pictures: Option<PathBuf>,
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

fn offer(id: &str) -> Option<&'static Offer> {
    OFFERS.iter().filter(|_| cfg!(feature = "llama")).chain([&PICTURES]).find(|offer| offer.id == id)
}

/// All that there is to get for the words. Empty if this app was built without the part that runs them.
pub fn offers(handle: &AppHandle) -> Vec<Shown> {
    if !cfg!(feature = "llama") {
        return vec![];
    }
    let now = inner(handle);
    OFFERS.iter().map(|offer| show(&now, offer)).collect()
}

/// The one for pictures.
pub fn pictures(handle: &AppHandle) -> Shown {
    show(&inner(handle), &PICTURES)
}

fn show(now: &Inner, offer: &Offer) -> Shown {
    let is_here = match &now.helper {
        _ if offer.id == PICTURES.id => now.pictures.is_some(),
        helper => helper.as_ref().is_some_and(|(id, _)| *id == offer.id),
    };
    Shown {
        id: offer.id,
        name: offer.name,
        made_by: offer.made_by,
        page: offer.page,
        terms: offer.terms,
        terms_page: offer.terms_page,
        bytes: offer.bytes,
        needs_mb: offer.needs_mb,
        in_use: is_here,
        getting: now.getting.as_ref().filter(|getting| getting.id == offer.id).map(|getting| getting.has),
        failed: now.failed.filter(|(id, _)| *id == offer.id).map(|(_, why)| why),
    }
}

fn changed(handle: &AppHandle) {
    let _ = handle.emit("offers", offers(handle));
    watch::tell(handle);
}

/// Puts to use what is here already.
pub fn start(handle: &AppHandle) {
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let Some(shelf) = shelf(&handle) else { return };
        if let Some(file) = shelf.open(&PICTURES).await {
            inner(&handle).pictures = Some(file);
            changed(&handle);
        }
        for offer in OFFERS.iter().filter(|_| cfg!(feature = "llama")) {
            if let Some(file) = shelf.open(offer).await {
                return put_to_use(&handle, offer, &file);
            }
        }
    });
}

fn put_to_use(handle: &AppHandle, offer: &Offer, file: &Path) {
    let helper = Helper::new(file).inspect_err(|error| log::note(&format!("the model does not start: {error}"))).ok();
    // The one before ends outside of the lock: it is a process, and may take a moment.
    let before = std::mem::replace(&mut inner(handle).helper, helper.map(|helper| (offer.id, helper)));
    drop(before);
    changed(handle);
}

/// The person has read what it is, and wants it. Any other one for the same goes once this one is here.
pub fn get(handle: &AppHandle, id: &str) -> bool {
    let Some(offer) = offer(id) else { return false };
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
    if offer.id == PICTURES.id {
        inner(handle).pictures = Some(file);
        // Not before there is a reason for it.
        if !system::may_see() {
            system::ask_to_see();
        }
        return Ok(());
    }
    put_to_use(handle, offer, &file);
    for other in OFFERS.iter().filter(|other| other.id != offer.id) {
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

/// Does without it again: back to set phrases, or to titles only. Frees the disk, too.
pub async fn remove(handle: &AppHandle, id: &str) -> bool {
    let gone: &[Offer] = if id == PICTURES.id { &[PICTURES] } else { OFFERS };
    if inner(handle).getting.as_ref().is_some_and(|getting| gone.iter().any(|offer| offer.id == getting.id)) {
        stop(handle);
    }
    let before = if id == PICTURES.id {
        inner(handle).pictures = None;
        None
    } else {
        inner(handle).helper.take()
    };
    drop(before);
    let mut is_gone = true;
    if let Some(shelf) = shelf(handle) {
        for offer in gone {
            is_gone &= shelf.remove(offer).await.is_ok();
        }
    }
    changed(handle);
    is_gone
}

/// What can tell what is on a picture. It takes up no room before it is used. None without it, and then no picture is taken.
pub fn judge(handle: &AppHandle) -> Option<Clip> {
    inner(handle).pictures.clone().map(Clip::new)
}

/// Whoever finds the words at this moment.
pub fn voice(handle: &AppHandle) -> Arc<dyn Fn() -> Box<dyn Model> + Send + Sync> {
    let handle = handle.clone();
    Arc::new(move || match &inner(&handle).helper {
        Some((_, helper)) => Box::new(helper.line(Rank::Chat)),
        None => Box::new(NoModel),
    })
}
