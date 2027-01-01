//! The models that the person may want: one that finds the words, of which there is never more than one here, one that tells what a text
//! means, by which a mascot remembers and knows what a window is about, and one that tells what is on a picture, for watch.rs. What
//! there is to get, getting it, and putting it to use.

use anone_mind::model::{Model, NoModel, Stop};
use anone_sense::{Clip, system};
use anone_voice::{FetchError, Helper, OFFERS, Offer, PICTURES, READER, Rank, Shelf, listen};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tauri::{AppHandle, Emitter, Manager, async_runtime::JoinHandle};

use crate::{log, manner, watch};

/// How much has to come in before the window hears of it.
const STEP: u64 = 4 << 20;

#[derive(Default)]
pub struct Words(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    /// Ready to be started. It takes up no room before there is something to say.
    helper: Option<(&'static str, Helper)>,
    reader: Option<Helper>,
    /// The file of the one for pictures, if it is here.
    pictures: Option<PathBuf>,
    getting: Option<Getting>,
    /// What comes after that, one by one.
    waiting: Vec<&'static Offer>,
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
    terms: &'static str,
    terms_page: &'static str,
    bytes: u64,
    job: Job,
    in_use: bool,
    /// How much of it is here, while it is coming.
    getting: Option<u64>,
    /// It comes after another one.
    waits: bool,
    failed: Option<&'static str>,
}

fn inner(handle: &AppHandle) -> MutexGuard<'_, Inner> {
    handle.state::<Words>().inner().0.lock().unwrap_or_else(PoisonError::into_inner)
}

fn shelf(handle: &AppHandle) -> Option<Shelf> {
    Some(Shelf::new(handle.path().app_local_data_dir().ok()?.join("models")))
}

/// Without the part that runs the others, only the one for pictures is of any use.
fn all() -> impl Iterator<Item = &'static Offer> {
    OFFERS.iter().chain([&READER]).filter(|_| cfg!(feature = "llama")).chain([&PICTURES])
}

/// What a model is for. There is one at a time for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Job {
    Words,
    Meanings,
    Pictures,
}

fn job(offer: &Offer) -> Job {
    match offer.id {
        id if id == READER.id => Job::Meanings,
        id if id == PICTURES.id => Job::Pictures,
        _ => Job::Words,
    }
}

fn offer(id: &str) -> Option<&'static Offer> {
    all().find(|offer| offer.id == id)
}

/// Opens the license of a model in the browser.
pub fn open_terms(id: &str) -> bool {
    offer(id).is_some_and(|offer| tauri_plugin_opener::open_url(offer.terms_page, None::<&str>).is_ok())
}

/// All that there is to get.
pub fn offers(handle: &AppHandle) -> Vec<Shown> {
    let now = inner(handle);
    all().map(|offer| show(&now, offer)).collect()
}

fn show(now: &Inner, offer: &Offer) -> Shown {
    Shown {
        id: offer.id,
        name: offer.name,
        made_by: offer.made_by,
        terms: offer.terms,
        terms_page: offer.terms_page,
        bytes: offer.bytes,
        job: job(offer),
        in_use: match job(offer) {
            Job::Words => now.helper.as_ref().is_some_and(|(id, _)| *id == offer.id),
            Job::Meanings => now.reader.is_some(),
            Job::Pictures => now.pictures.is_some(),
        },
        getting: now.getting.as_ref().filter(|getting| getting.id == offer.id).map(|getting| getting.has),
        waits: now.waiting.iter().any(|waits| waits.id == offer.id),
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
        let mut found = vec![];
        for offer in all() {
            if !found.contains(&job(offer))
                && let Some(file) = shelf.open(offer).await
            {
                put_to_use(&handle, offer, &file);
                found.push(job(offer));
            }
        }
    });
}

fn put_to_use(handle: &AppHandle, offer: &Offer, file: &Path) {
    let helper = match job(offer) {
        Job::Words => Helper::new(file),
        Job::Meanings => Helper::reader(file),
        Job::Pictures => {
            inner(handle).pictures = Some(file.into());
            return changed(handle);
        }
    };
    let helper = helper.inspect_err(|error| log::note(&format!("the model does not start: {error}"))).ok();
    // The one before ends outside of the lock: it is a process, and may take a moment.
    let before = {
        let mut now = inner(handle);
        match job(offer) {
            Job::Meanings => std::mem::replace(&mut now.reader, helper),
            _ => std::mem::replace(&mut now.helper, helper.map(|helper| (offer.id, helper))).map(|(_, helper)| helper),
        }
    };
    drop(before);
    changed(handle);
}

/// The person has read what it is, and wants it. Any other one for the same goes once this one is here. While another one is coming,
/// it waits.
pub fn get(handle: &AppHandle, id: &str) -> bool {
    let Some(offer) = offer(id) else { return false };
    let mut now = inner(handle);
    if let Some(getting) = &now.getting {
        if getting.id != offer.id && now.waiting.iter().all(|waits| waits.id != offer.id) {
            now.waiting.push(offer);
        }
        drop(now);
        changed(handle);
        return true;
    }
    // Why another one did not come is still to be read.
    now.failed = now.failed.filter(|(id, _)| *id != offer.id);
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
            now.failed = why.map(|why| (offer.id, why)).or(now.failed);
        }
        changed(&app);
        next(&app);
    });
    now.getting = Some(Getting { id: offer.id, has: 0, task });
    drop(now);
    changed(handle);
    true
}

/// Begins with the one that has waited the longest.
fn next(handle: &AppHandle) {
    let next = {
        let mut now = inner(handle);
        if now.getting.is_some() || now.waiting.is_empty() { None } else { Some(now.waiting.remove(0)) }
    };
    if let Some(offer) = next {
        get(handle, offer.id);
    }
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
    // Not before there is a reason for it.
    if job(offer) == Job::Pictures && !system::may_see() {
        system::ask_to_see();
    }
    for other in all().filter(|other| other.id != offer.id && job(other) == job(offer)) {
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
    next(handle);
}

/// Does without it from now on, and for words, without any. Frees the disk, too.
pub async fn remove(handle: &AppHandle, id: &str) -> bool {
    let Some(offer) = offer(id) else { return false };
    let same = || all().filter(|other| job(other) == job(offer));
    inner(handle).waiting.retain(|waits| same().all(|other| other.id != waits.id));
    let is_coming = inner(handle).getting.as_ref().is_some_and(|getting| same().any(|other| other.id == getting.id));
    if is_coming {
        stop(handle);
    }
    let before = {
        let mut now = inner(handle);
        match job(offer) {
            Job::Words => now.helper.take().map(|(_, helper)| helper),
            Job::Meanings => now.reader.take(),
            Job::Pictures => {
                now.pictures = None;
                None
            }
        }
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

/// Whether that one is good enough to find what to say, too.
pub fn finds_replies(handle: &AppHandle) -> bool {
    inner(handle).helper.as_ref().and_then(|(id, _)| offer(id)).is_some_and(|offer| offer.replies)
}

/// The person is about to say something. Until they have written it, the model can get ready.
pub fn get_ready(handle: &AppHandle) {
    if !finds_replies(handle) {
        return;
    }
    let (voice, manner) = (voice(handle), manner::now(handle));
    // Their words come after it in the line, and find the examples read.
    tauri::async_runtime::spawn_blocking(move || listen(manner, &mut *voice(), &Stop::default()));
}

/// The model that can tell what a text means, with its name.
pub fn meanings(handle: &AppHandle) -> Option<(&'static str, Box<dyn Model>)> {
    inner(handle).reader.as_ref().map(|helper| (READER.id, Box::new(helper.line(Rank::Chat)) as _))
}
