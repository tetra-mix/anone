//! A mascot before the server knows it: while it is made, and for as long as its person lives alone with it. All of it is in a
//! file on this PC. So nobody needs a code or a network to begin, and whatever goes wrong, nothing is lost.

use anone_core::{
    Api, Error,
    types::{Account, ErrorCode, Look, Me, NewAccount},
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use crate::{App, credentials, log, stage};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Newborn {
    /// What it is like follows from this. It keeps it when it is registered.
    mascot_id: Uuid,
    look: Option<Look>,
    /// Empty until it has one.
    name: String,
    /// What its person is called. Empty until they have said so.
    #[serde(default)]
    person: String,
    /// It has come out of the window, and lives on the desktop.
    #[serde(default)]
    moved_in: bool,
}

impl Newborn {
    pub fn mascot(&self) -> Uuid {
        self.mascot_id
    }

    pub fn has_moved_in(&self) -> bool {
        self.moved_in
    }

    pub fn person(&self) -> &str {
        &self.person
    }

    /// The person, as the rest of the app knows one.
    pub fn me(&self) -> Me {
        Me {
            // Nobody else ever sees it. The one that others see comes with the account.
            user_id: self.mascot_id,
            name: self.person.clone(),
            mascot_id: self.mascot_id,
            mascot_name: self.name.clone(),
            look: self.look.clone(),
            nature: Default::default(),
            fondness: Default::default(),
            loose: false,
            rest_until: None,
            remembers: None,
            answers_by: None,
        }
    }
}

fn file(app: &AppHandle) -> Option<PathBuf> {
    stage::config_file(app, "newborn")
}

fn secret(app: &App) -> String {
    format!("{}/newborn", app.profile)
}

/// Goes on where the person stopped.
pub fn resume(handle: &AppHandle) {
    let read = || serde_json::from_slice::<Newborn>(&std::fs::read(file(handle)?).ok()?).ok();
    if let Some(newborn) = read() {
        *handle.state::<App>().newborn.lock().unwrap() = Some(newborn);
    }
}

/// With the first look a mascot is there.
pub fn dress(handle: &AppHandle, look: Look) {
    change(handle, |newborn| newborn.look = Some(look));
}

pub fn call(handle: &AppHandle, name: &str) {
    change(handle, |newborn| newborn.name = name.into());
}

pub fn introduce(handle: &AppHandle, person: &str) {
    change(handle, |newborn| newborn.person = person.into());
}

/// Whether all is there for it to live here. From then on it does, also after the app was closed.
pub fn moves_in(handle: &AppHandle) -> Option<Newborn> {
    let app = handle.state::<App>();
    let is_ready =
        app.newborn.lock().unwrap().as_ref().is_some_and(|new| !new.name.is_empty() && !new.person.is_empty());
    if is_ready {
        change(handle, |newborn| newborn.moved_in = true);
    }
    app.newborn.lock().unwrap().clone().filter(|_| is_ready)
}

/// Registers both of them with a code, which also makes them friends of whoever gave it. The same again is the same account,
/// so nothing is lost when the answer does not come.
pub async fn join(handle: &AppHandle, code: &str) -> Result<(), Error> {
    let app = handle.state::<App>();
    let newborn = app.newborn.lock().unwrap().clone().ok_or(Error::Refused(ErrorCode::NotFound))?;
    let known = credentials::load(&secret(&app)).await.ok().flatten();
    let account = match known.filter(|account| account.mascot_id == newborn.mascot_id) {
        Some(account) => account,
        None => {
            let account = Account::new(newborn.mascot_id);
            credentials::save(&secret(&app), &account).await;
            account
        }
    };
    let new = NewAccount {
        token: account.token,
        mascot_id: newborn.mascot_id,
        name: newborn.person,
        mascot_name: newborn.name,
        look: newborn.look,
        code: code.into(),
    };
    let account = Api::join(&app.server, &new).await?;
    let saved = credentials::save(&app.profile, &account).await;
    app.leave().await;
    app.begin(handle, &account, saved);
    if saved {
        forget(handle).await;
    }
    Ok(())
}

/// The server knows it now, or the person begins anew.
pub async fn forget(handle: &AppHandle) {
    let app = handle.state::<App>();
    app.newborn.lock().unwrap().take();
    if let Some(file) = file(handle).filter(|file| file.exists()) {
        let _ = std::fs::remove_file(file);
        credentials::forget(&secret(&app)).await;
    }
}

/// Changes it, and keeps that.
fn change(handle: &AppHandle, change: impl FnOnce(&mut Newborn)) {
    let app = handle.state::<App>();
    let newborn = {
        let mut newborn = app.newborn.lock().unwrap();
        let new = || Newborn {
            mascot_id: Uuid::new_v4(),
            look: None,
            name: String::new(),
            person: String::new(),
            moved_in: false,
        };
        let newborn = newborn.get_or_insert_with(new);
        change(newborn);
        newborn.clone()
    };
    if let Some(file) = file(handle)
        && let Err(error) = stage::write_config(&file, &newborn)
    {
        log::note(&format!("the new mascot was not saved: {error}"));
    }
    let _ = handle.emit("snapshot", app.snapshot());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One that was made half with the version before, which began with a code.
    #[test]
    fn whoever_was_in_the_middle_of_it_can_go_on() {
        let before =
            r#"{"mascotId":"00000000-0000-4000-8000-000000000001","code":"x","look":null,"name":"ポポ","awake":true}"#;
        let newborn: Newborn = serde_json::from_str(before).unwrap();
        assert_eq!((newborn.name.as_str(), newborn.person(), newborn.has_moved_in()), ("ポポ", "", false));
    }
}
