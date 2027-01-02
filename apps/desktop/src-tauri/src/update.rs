//! Newer versions of the app. It looks for them by itself, and the person decides when to change to one.
//!
//! A new version counts only if it is signed with the key whose public half is in tauri.conf.json. Without a key there nobody
//! looks for anything, so an app that someone builds for themselves stays as it is.

use serde::Serialize;
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, Update, UpdaterExt};
use tokio::time::sleep;

use crate::{App, gift, log, menu};

/// The first time, the mascot is to be there before anything else happens.
const FIRST: Duration = Duration::from_secs(60);
const AGAIN: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Default)]
pub struct Updates(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    found: Option<Update>,
    /// How much of it is here, from 0 to 1.
    getting: Option<f64>,
    /// The version that the person does not want to hear of beside the mascot until the app starts the next time.
    put_off: Option<String>,
}

impl Inner {
    fn tells(&self) -> bool {
        self.found.as_ref().is_some_and(|update| self.put_off.as_ref() != Some(&update.version))
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    version: String,
    /// Whether this app can change to a newer one at all.
    possible: bool,
    pub next: Option<String>,
    /// Whether it is said beside the mascot as well.
    tells: bool,
    getting: Option<f64>,
}

fn is_possible(handle: &AppHandle) -> bool {
    let key = handle.config().plugins.0.get("updater").and_then(|updater| updater["pubkey"].as_str());
    key.is_some_and(|key| !key.is_empty())
}

pub fn shown(handle: &AppHandle) -> Shown {
    let now = handle.state::<Updates>();
    let now = now.0.lock().unwrap();
    Shown {
        version: handle.package_info().version.to_string(),
        possible: is_possible(handle),
        next: now.found.as_ref().map(|update| update.version.clone()),
        tells: now.tells(),
        getting: now.getting,
    }
}

/// Whether the person is to hear of a newer one beside the mascot. See gift.rs.
pub fn tells(handle: &AppHandle) -> bool {
    handle.state::<Updates>().0.lock().unwrap().tells()
}

/// The page with what is new in the newer one. Every release has the name of its version, see docs/release.md.
pub fn notes(handle: &AppHandle) -> Option<String> {
    shown(handle).next.map(|version| format!("https://github.com/tetra-mix/anone/releases/tag/v{version}"))
}

/// Not now. The menus and the home go on saying that there is one.
pub fn put_off(handle: &AppHandle) {
    change(handle, |now| now.put_off = now.found.as_ref().map(|update| update.version.clone()));
    gift::update(handle);
}

fn change(handle: &AppHandle, change: impl FnOnce(&mut Inner)) {
    change(&mut handle.state::<Updates>().0.lock().unwrap());
    let _ = handle.emit("update", shown(handle));
}

pub fn start(handle: &AppHandle) {
    if !is_possible(handle) {
        return;
    }
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        sleep(FIRST).await;
        loop {
            let _ = look(&handle).await;
            sleep(AGAIN).await;
        }
    });
}

/// Whether there is a newer one.
pub async fn look(handle: &AppHandle) -> Result<(), &'static str> {
    let failed = |error| {
        log::note(&format!("no word of a newer version: {error}"));
        "OFFLINE"
    };
    let found = handle.updater().map_err(failed)?.check().await.map_err(failed)?;
    let version = found.as_ref().map(|update| update.version.clone());
    change(handle, |now| {
        // What is on its way stays what it is.
        if now.getting.is_none() {
            now.found = found;
        }
    });
    if let Some(version) = version {
        menu::tell_update(handle, &version);
        gift::update(handle);
    }
    Ok(())
}

/// Gets the newer one, ends this one and starts that.
pub async fn install(handle: &AppHandle) -> Result<(), &'static str> {
    let update = {
        let now = handle.state::<Updates>();
        let mut now = now.0.lock().unwrap();
        if now.getting.is_some() {
            return Err("CONFLICT");
        }
        let update = now.found.clone().ok_or("CONFLICT")?;
        now.getting = Some(0.0);
        // From wherever they have begun it, beside the mascot is how far it is.
        now.put_off = None;
        update
    };
    let _ = handle.emit("update", shown(handle));
    gift::update(handle);
    let done = change_to(handle, &update).await;
    change(handle, |now| now.getting = None);
    done
}

async fn change_to(handle: &AppHandle, update: &Update) -> Result<(), &'static str> {
    let (mut has, mut shown) = (0, 0);
    let on_part = |part: usize, all: Option<u64>| {
        has += part as u64;
        let Some(all) = all.filter(|all| *all > 0) else { return };
        // There are thousands of parts, and the window wants to hear of a hundred.
        if has * 100 / all > shown {
            shown = has * 100 / all;
            change(handle, |now| now.getting = Some(has as f64 / all as f64));
        }
    };
    let bytes = update.download(on_part, || ()).await.map_err(|error| {
        log::note(&format!("the newer version did not come: {error}"));
        if matches!(error, Error::Reqwest(_) | Error::Network(_)) { "OFFLINE" } else { "INTERNAL" }
    })?;
    let app = handle.state::<App>();
    // A guest goes home first. On Windows the next step does not come back.
    app.leave().await;
    app.let_another_in();
    if let Err(error) = update.install(bytes) {
        log::note(&format!("the newer version was not installed: {error}"));
        // So that no second one starts beside this one.
        app.is_alone(handle);
        app.open(handle).await;
        return Err("DISK");
    }
    handle.restart()
}
