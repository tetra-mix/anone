//! A mascot before the server knows it: while it is made, and for as long as its person lives alone with it. All of it is in a
//! file on this PC. So nobody needs a code or a network to begin, and whatever goes wrong, nothing is lost.

use anone_core::{
    Api, Error,
    types::{Account, ErrorCode, Friend, Invite, Look, Me, NewAccount},
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::Duration};
use tauri::{AppHandle, Emitter, Manager};
use tokio::time::sleep;
use uuid::Uuid;

use crate::{App, credentials, diary, log, stage};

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
    /// The server knows it. Its account waits where the system keeps secrets, until it has moved in.
    #[serde(default)]
    registered: bool,
    /// The same account, for when that place cannot be written to. It is never in the file.
    #[serde(skip)]
    account: Option<Account>,
    /// Those whom it has got to know before it moves in.
    #[serde(default)]
    friends: Vec<Friend>,
    /// The person has read what friends are told.
    #[serde(default)]
    explained: bool,
    /// The friend that it goes to see first.
    #[serde(default)]
    sent_to: Option<Uuid>,
    /// The server knew it once, and was asked to forget it. An account that is still on this PC is good for nothing.
    #[serde(default)]
    left: bool,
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

    pub fn is_explained(&self) -> bool {
        self.explained
    }

    pub fn goes_to(&self) -> Option<Uuid> {
        self.sent_to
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

/// The account that waits for it, if there is one.
async fn account(app: &App, newborn: &Newborn) -> Option<Account> {
    let kept = match &newborn.account {
        Some(account) => Some(account.clone()),
        None => credentials::load(&secret(app)).await.ok().flatten(),
    };
    kept.filter(|account| account.mascot_id == newborn.mascot_id)
}

/// Registers both of them, which makes them friends of whoever gave the code. Without one they begin alone, to invite others. The
/// same again is the same account, so nothing is lost when the answer does not come.
async fn register(handle: &AppHandle, code: Option<&str>) -> Result<Account, Error> {
    let app = handle.state::<App>();
    let newborn = app.newborn.lock().unwrap().clone().ok_or(Error::Refused(ErrorCode::NotFound))?;
    let account = match account(&app, &newborn).await {
        Some(account) => account,
        None => {
            let account = Account::new(newborn.mascot_id);
            credentials::save(&secret(&app), &account).await;
            change(handle, |newborn| newborn.account = Some(account.clone()));
            account
        }
    };
    let new = NewAccount {
        token: account.token,
        mascot_id: newborn.mascot_id,
        name: newborn.person,
        mascot_name: newborn.name,
        look: newborn.look,
        code: code.map(Into::into),
    };
    Api::join(&app.server, &new).await
}

/// Registers whoever lives here alone so far, and lets them go on with the server.
pub async fn join(handle: &AppHandle, code: Option<&str>) -> Result<(), Error> {
    let account = register(handle, code).await?;
    handle.state::<App>().leave().await;
    begin_as(handle, &account).await;
    Ok(())
}

async fn begin_as(handle: &AppHandle, account: &Account) {
    let app = handle.state::<App>();
    let saved = credentials::save(&app.profile, account).await;
    app.begin(handle, account, saved);
    if saved {
        forget(handle).await;
    }
}

/// It has moved in, now or before. The server may know it already.
pub async fn begin(handle: &AppHandle, newborn: &Newborn) {
    let app = handle.state::<App>();
    let account = if newborn.registered { account(&app, newborn).await } else { None };
    match account {
        Some(account) => begin_as(handle, &account).await,
        None => app.begin_alone(handle, newborn),
    }
}

/// How often the server is asked again when no answer comes. It may have done it, and only the answer was lost.
const TRIES: u32 = 3;

/// The server forgets both of them. They go on here as if it had never known them, and the mascot keeps its memory.
pub async fn leave_server(handle: &AppHandle) -> Result<(), Error> {
    let app = handle.state::<App>();
    let engine = app.engine().filter(|_| !app.is_alone_here()).ok_or(Error::Refused(ErrorCode::Conflict))?;
    let state = engine.view().borrow().state.clone().ok_or(Error::Offline)?;
    for tried in 1.. {
        match engine.api().leave().await {
            // It does not know them any more.
            Ok(()) | Err(Error::Refused(ErrorCode::Unauthorized)) => break,
            Err(Error::Offline) if tried < TRIES => sleep(Duration::from_secs(1)).await,
            Err(error) => return Err(error),
        }
    }
    change(handle, |newborn| {
        *newborn = Newborn {
            mascot_id: state.me.mascot_id,
            look: state.me.look,
            name: state.me.mascot_name,
            person: state.me.name,
            moved_in: true,
            registered: false,
            account: None,
            friends: vec![],
            explained: true,
            sent_to: None,
            left: true,
        }
    });
    for friend in &state.friends {
        let forgotten = diary::with(handle, |store| store.forget_friend(friend.mascot_id, friend.user_id));
        if let Err(error) = forgotten {
            log::note(&format!("a friend was not forgotten: {error}"));
        }
    }
    app.leave().await;
    app.drafts.lock().unwrap().clear();
    credentials::forget(&app.profile).await;
    let newborn = app.newborn.lock().unwrap().clone().expect("it was written just now");
    app.begin_alone(handle, &newborn);
    diary::changed(handle);
    Ok(())
}

/// Whether the server was asked to forget whoever lives here, and nobody has registered since.
pub fn has_left(handle: &AppHandle) -> bool {
    handle.state::<App>().newborn.lock().unwrap().as_ref().is_some_and(|newborn| newborn.left)
}

/// The server, for whoever is still being made. They are registered by now, or else this does it, with the code if there is one.
async fn server(handle: &AppHandle, code: Option<&str>) -> Result<Api, Error> {
    let app = handle.state::<App>();
    let api = |account: &Account| Api::new(&app.server, &account.token).with_own_head();
    let registered = app.newborn.lock().unwrap().clone().filter(|new| new.registered);
    if let Some(newborn) = registered
        && let Some(account) = self::account(&app, &newborn).await
    {
        let api = api(&account);
        if let Some(code) = code {
            api.redeem_invite(code).await?;
        }
        return Ok(api);
    }
    let account = register(handle, code).await?;
    change(handle, |newborn| newborn.registered = true);
    Ok(api(&account))
}

/// Makes friends with whoever gave the code, before it has moved in.
pub async fn befriend(handle: &AppHandle, code: &str) -> Result<(), Error> {
    let friends = server(handle, Some(code)).await?.state().await?.friends;
    change(handle, |newborn| newborn.friends = friends);
    Ok(())
}

/// A code for a friend, before it has moved in.
pub async fn invite(handle: &AppHandle) -> Result<Invite, Error> {
    server(handle, None).await?.create_invite().await
}

/// The person has read what friends are told.
pub fn has_explained(handle: &AppHandle) {
    change(handle, |newborn| newborn.explained = true);
}

/// It goes to see that friend as soon as it has moved in.
pub fn send_to(handle: &AppHandle, friend: Uuid) {
    change(handle, |newborn| newborn.sent_to = Some(friend));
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
            registered: false,
            account: None,
            friends: vec![],
            explained: false,
            sent_to: None,
            left: false,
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
    let _ = handle.emit("snapshot", app.snapshot(handle));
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
