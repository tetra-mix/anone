//! A mascot from the invite to the moment it knows its person. Until then it lives on this PC only: the server hears of it
//! when all of it is there. So whatever goes wrong before, nothing is lost and nothing is left half done.

use anone_core::{
    Actor, Api, Cue, Entrance, Error, Place, Scene,
    types::{Account, ErrorCode, Look, NewAccount},
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use crate::{App, credentials, log, stage};

/// What is kept when the app is closed in between. The secret of the account to be is in the system's store.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Newborn {
    /// What it is like follows from this, and so does the first thing it does. It keeps it when it is registered.
    mascot_id: Uuid,
    code: String,
    look: Option<Look>,
    /// Empty until it is called.
    name: String,
    awake: bool,
}

pub struct Cradle {
    pub newborn: Newborn,
    account: Account,
}

fn file(app: &AppHandle) -> Option<PathBuf> {
    stage::config_file(app, "newborn")
}

fn secret(app: &App) -> String {
    format!("{}/newborn", app.profile)
}

/// Goes on where the person stopped.
pub async fn resume(handle: &AppHandle) {
    let read = || serde_json::from_slice::<Newborn>(&std::fs::read(file(handle)?).ok()?).ok();
    let Some(newborn) = read() else { return };
    let app = handle.state::<App>();
    let known =
        credentials::load(&secret(&app)).await.ok().flatten().filter(|account| account.mascot_id == newborn.mascot_id);
    let account = match known {
        Some(account) => account,
        None => keep_secret(&app, newborn.mascot_id).await,
    };
    *app.cradle.lock().unwrap() = Some(Cradle { newborn, account });
    show(handle);
}

async fn keep_secret(app: &App, mascot: Uuid) -> Account {
    let account = Account::new(mascot);
    credentials::save(&secret(app), &account).await;
    account
}

/// Takes a code that works. With the first one a mascot is there, and with another one it is still the same.
pub async fn bring(handle: &AppHandle, code: &str) -> Result<(), Error> {
    let app = handle.state::<App>();
    Api::check_code(&app.server, code).await?;
    if change(handle, |newborn| newborn.code = code.into()) {
        return Ok(());
    }
    let newborn =
        Newborn { mascot_id: Uuid::new_v4(), code: code.into(), look: None, name: String::new(), awake: false };
    let account = keep_secret(&app, newborn.mascot_id).await;
    app.cradle.lock().unwrap().get_or_insert(Cradle { newborn, account });
    change(handle, |_| {});
    Ok(())
}

pub fn dress(handle: &AppHandle, look: Look) {
    change(handle, |newborn| newborn.look = Some(look));
}

/// It wakes up when it is called by its name.
pub fn call(handle: &AppHandle, name: &str) {
    change(handle, |newborn| {
        newborn.name = name.into();
        newborn.awake = true;
    });
}

/// The person has told it who they are. Now both of them move in.
pub async fn move_in(handle: &AppHandle, name: &str) -> Result<(), Error> {
    let app = handle.state::<App>();
    let new = {
        let cradle = app.cradle.lock().unwrap();
        let Cradle { newborn, account } = cradle.as_ref().ok_or(Error::Refused(ErrorCode::NotFound))?;
        NewAccount {
            token: account.token.clone(),
            mascot_id: newborn.mascot_id,
            name: name.into(),
            mascot_name: newborn.name.clone(),
            look: newborn.look.clone(),
            code: newborn.code.clone(),
        }
    };
    let account = Api::join(&app.server, &new).await?;
    let saved = credentials::save(&app.profile, &account).await;
    app.cradle.lock().unwrap().take();
    forget(handle).await;
    app.begin(handle, &account, saved);
    Ok(())
}

/// It has grown out of the cradle.
pub async fn forget(handle: &AppHandle) {
    if let Some(file) = file(handle).filter(|file| file.exists()) {
        let _ = std::fs::remove_file(file);
        credentials::forget(&secret(&handle.state::<App>())).await;
    }
}

/// Says whether there is a newborn. What has changed is kept, and seen on the desktop and in the window.
fn change(handle: &AppHandle, change: impl FnOnce(&mut Newborn)) -> bool {
    let app = handle.state::<App>();
    let newborn = {
        let mut cradle = app.cradle.lock().unwrap();
        let Some(Cradle { newborn, .. }) = cradle.as_mut() else { return false };
        change(newborn);
        newborn.clone()
    };
    if let Some(file) = file(handle)
        && let Err(error) = stage::write_config(&file, &newborn)
    {
        log::note(&format!("the new mascot was not saved: {error}"));
    }
    show(handle);
    true
}

fn show(handle: &AppHandle) {
    let app = handle.state::<App>();
    let scene = app.cradle.lock().unwrap().as_ref().map(|cradle| scene(&cradle.newborn));
    if let Some(scene) = scene {
        stage::show_newborn(handle, scene);
    }
    let _ = handle.emit("snapshot", app.snapshot());
}

fn scene(newborn: &Newborn) -> Scene {
    let actor = Actor {
        mascot_id: newborn.mascot_id,
        place: Place::Own,
        name: newborn.name.clone(),
        look: newborn.look.clone(),
        nature: Default::default(),
        owner_name: None,
        leaves_at: None,
        bond: Default::default(),
        fondness: Default::default(),
        loose: false,
        pin: None,
        thinking: false,
        asleep: !newborn.awake,
        mood: None,
        errand: None,
        says: None,
        // The cues of a registered mascot begin at 1.
        cue: newborn.awake.then_some(Cue { id: 0, entrance: Entrance::Born }),
    };
    Scene { actors: vec![actor], ..Scene::default() }
}
