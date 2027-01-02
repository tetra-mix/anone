#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod chatter;
mod commands;
mod credentials;
mod diary;
mod gift;
mod head;
#[cfg(target_os = "macos")]
mod keep;
mod log;
mod manner;
mod menu;
mod network;
mod newborn;
mod outings;
#[cfg(target_os = "linux")]
mod revive;
mod stage;
#[cfg(feature = "ambit")]
mod theater;
#[cfg(all(target_os = "linux", debug_assertions))]
mod try_eyes;
mod update;
mod wardrobe;
mod watch;
mod windows;
mod words;

use anone_core::{Api, Engine, View, types::Account};
use anone_head::Head;
use serde::Serialize;
use std::{
    collections::HashMap,
    fs::{File, TryLockError},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use uuid::Uuid;

/// Set when building an app to hand out.
const SERVER: &str = match option_env!("ANONE_SERVER_URL") {
    Some(url) => url,
    None => "http://localhost:8787",
};

pub struct App {
    pub server: String,
    /// Lets one PC run the app for several people, to try visits alone.
    pub profile: String,
    session: Mutex<Option<Session>>,
    /// Who lives here as long as the server does not know them.
    pub newborn: Mutex<Option<newborn::Newborn>>,
    pub drafts: Mutex<HashMap<Uuid, String>>,
    pub chat_with: Mutex<Option<Uuid>>,
    /// Whose menu is open. None: that of the cushion.
    pub menu_of: Mutex<Option<Uuid>>,
    /// Where the one that the person talks to has its feet in the window of the home.
    pub indoors_at: Mutex<Option<(f64, f64)>>,
    /// How high what is in the windows beside the mascots is, in logical pixels.
    pub heights: Mutex<HashMap<String, f64>>,
    /// What the person would like to see on their mascot, until the window of the home has taken that.
    pub tries: Mutex<Option<String>>,
    /// The system did not say whether someone has signed in here before.
    unreadable: AtomicBool,
    /// Ambit cannot draw the mascots, so they are simple drawings.
    pub drawn_simply: AtomicBool,
    /// Held for as long as the app runs.
    lock: Mutex<Option<File>>,
}

struct Kind {
    has_own_head: bool,
    saved: bool,
    alone: bool,
}

struct Session {
    mascot: Uuid,
    /// None: the server thinks for the mascot, as in version 1.
    head: Option<Head>,
    engine: Arc<Engine>,
    saved: bool,
    /// Nobody is registered. So there are no friends, and no server either.
    alone: bool,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    signed_in: bool,
    saved: bool,
    alone: bool,
    unreadable: bool,
    drawn_simply: bool,
    /// Whatever the own mascot hears and says stays on this PC.
    own_head: bool,
    /// Friends do not learn the address of this PC.
    relay_only: bool,
    /// The own mascot visits friends when it feels like it.
    goes_by_itself: bool,
    newborn: Option<newborn::Newborn>,
    #[serde(flatten)]
    view: View,
}

impl App {
    pub fn engine(&self) -> Option<Arc<Engine>> {
        self.session.lock().unwrap().as_ref().map(|s| s.engine.clone())
    }

    /// The one that lives here.
    pub fn mascot(&self) -> Option<Uuid> {
        self.session.lock().unwrap().as_ref().map(|s| s.mascot)
    }

    /// The one that lives here, or the one that is being made.
    pub fn any_mascot(&self) -> Option<Uuid> {
        self.mascot().or_else(|| self.newborn.lock().unwrap().as_ref().map(newborn::Newborn::mascot))
    }

    /// Whether whoever lives here is not registered.
    pub fn is_alone_here(&self) -> bool {
        self.session.lock().unwrap().as_ref().is_some_and(|s| s.alone)
    }

    /// Only if the own mascot thinks here. Gets its ID, too.
    pub fn with_head<T>(&self, action: impl FnOnce(&Head, Uuid) -> T) -> Option<T> {
        let session = self.session.lock().unwrap();
        let session = session.as_ref()?;
        session.head.as_ref().map(|head| action(head, session.mascot))
    }

    pub fn snapshot(&self, handle: &AppHandle) -> Snapshot {
        let drawn_simply = self.drawn_simply.load(Ordering::Relaxed);
        let (relay_only, goes_by_itself) = (network::relay_only(handle), outings::by_itself(handle));
        match &*self.session.lock().unwrap() {
            Some(session) => Snapshot {
                signed_in: true,
                saved: session.saved,
                alone: session.alone,
                own_head: session.head.is_some(),
                relay_only,
                goes_by_itself,
                drawn_simply,
                view: session.engine.view().borrow().clone(),
                ..Snapshot::default()
            },
            None => {
                let newborn = self.newborn.lock().unwrap().clone();
                let unreadable = self.unreadable.load(Ordering::Relaxed);
                Snapshot { newborn, unreadable, drawn_simply, relay_only, goes_by_itself, ..Snapshot::default() }
            }
        }
    }

    /// Goes on as whoever lives here already, or lets the person make their mascot.
    pub async fn open(&self, handle: &AppHandle) {
        if self.newborn.lock().unwrap().is_none() && self.engine().is_none() {
            newborn::resume(handle);
        }
        if newborn::has_left(handle) {
            credentials::forget(&self.profile).await;
        }
        let known = match newborn::has_left(handle) {
            true => Ok(None),
            false => credentials::load(&self.profile).await,
        };
        // Someone may have moved in while the system asked for permission.
        if self.engine().is_some() {
            return;
        }
        self.unreadable.store(known.is_err(), Ordering::Relaxed);
        if let Ok(Some(account)) = known {
            self.begin(handle, &account, true);
            newborn::forget(handle).await;
            windows::close_setup(handle);
            return;
        }
        let newborn = self.newborn.lock().unwrap().clone().filter(newborn::Newborn::has_moved_in);
        if let Some(newborn) = newborn {
            newborn::begin(handle, &newborn).await;
            return;
        }
        let _ = handle.emit("snapshot", self.snapshot(handle));
        let _ = windows::open_home(handle);
    }

    /// Whether this is the only one that runs for this profile. Two would take the mascot from each other again and again.
    pub fn is_alone(&self, handle: &AppHandle) -> bool {
        let Some(file) = stage::config_file(handle, "lock") else { return true };
        let _ = file.parent().map(std::fs::create_dir_all);
        let Ok(file) = File::create(file) else { return true };
        if let Err(TryLockError::WouldBlock) = file.try_lock() {
            return false;
        }
        *self.lock.lock().unwrap() = Some(file);
        true
    }

    pub fn begin(&self, handle: &AppHandle, account: &Account, saved: bool) {
        let api = Api::new(&self.server, &account.token);
        // To go back to version 1, for as long as servers can still think.
        let has_own_head = !std::env::var("ANONE_BRAIN").is_ok_and(|brain| brain == "server");
        let api = if has_own_head { api.with_own_head() } else { api };
        if has_own_head {
            // The system may ask the person for it. Nobody waits for that: until then there are no visits.
            let (api, profile) = (api.clone(), self.profile.clone());
            tauri::async_runtime::spawn(async move {
                if let Some(key) = credentials::key(&profile).await {
                    api.use_key(key);
                }
            });
        }
        self.begin_with(handle, api, account.mascot_id, Kind { has_own_head, saved, alone: false });
    }

    /// Nobody but the one at this PC knows of them.
    pub fn begin_alone(&self, handle: &AppHandle, newborn: &newborn::Newborn) {
        let kind = Kind { has_own_head: true, saved: true, alone: true };
        self.begin_with(handle, Api::alone(newborn.me()), newborn.mascot(), kind);
    }

    fn begin_with(&self, handle: &AppHandle, api: Api, mascot: Uuid, kind: Kind) {
        let Kind { has_own_head, saved, alone } = kind;
        windows::set_in_dock(handle, false);
        api.use_relay_only(network::relay_only(handle));
        let engine = Arc::new(Engine::start(api, stage::WindowStage::new(handle.clone())));
        let mut view = engine.view();
        *self.session.lock().unwrap() = Some(Session { mascot, head: None, engine: engine.clone(), saved, alone });
        if has_own_head {
            // It looks for its memory by who has signed in.
            let head = head::start(handle, engine);
            // They may have signed out again meanwhile.
            if let Some(session) = self.session.lock().unwrap().as_mut() {
                session.head = Some(head);
            }
        }

        let handle = handle.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let app = handle.state::<App>();
                // The menu waits for the main thread, which may want to see the engine as well. So do not hold on to it.
                let now = view.borrow_and_update().clone();
                menu::update(&handle, &now);
                let _ = handle.emit("snapshot", app.snapshot(&handle));
                if view.changed().await.is_err() {
                    return;
                }
            }
        });
    }

    pub async fn sign_out(&self, handle: &AppHandle) {
        watch::drop_it(handle);
        self.leave().await;
        credentials::forget(&self.profile).await;
        newborn::forget(handle).await;
        self.drafts.lock().unwrap().clear();
        menu::update(handle, &View::default());
        let _ = handle.emit("snapshot", self.snapshot(handle));
        diary::changed(handle);
    }

    /// Another one may start for this profile before this one has ended.
    pub fn let_another_in(&self) {
        self.lock.lock().unwrap().take();
    }

    pub async fn leave(&self) {
        let session = self.session.lock().unwrap().take();
        if let Some(session) = session {
            session.engine.stop().await;
        }
    }
}

pub fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64)
}

pub fn quit(handle: &AppHandle) {
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        handle.state::<App>().leave().await;
        handle.exit(0);
    });
}

/// Who the app runs as. An update puts a new app in the place of the old one, so what is to outlast it is in a file beside the
/// data: the name of a profile, in `profile`.
fn profile_of(asked: Option<String>, folder: Option<PathBuf>) -> String {
    asked
        .or_else(|| std::fs::read_to_string(folder?.join("profile")).ok())
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "default".into())
}

fn main() {
    // The process of the model, which the app starts for itself. It has no window.
    #[cfg(feature = "llama")]
    if let [_, flag, model] = &std::env::args_os().collect::<Vec<_>>()[..] {
        if flag == anone_voice::FLAG {
            anone_voice::serve(model.as_ref());
        }
        if flag == anone_voice::READER_FLAG {
            anone_voice::serve_reader(model.as_ref());
        }
    }
    #[cfg(target_os = "linux")]
    anone_stage::desktop::prepare();
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(keep::plugin());
    #[cfg(target_os = "linux")]
    let builder = builder.plugin(revive::plugin());
    builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(stage::Shared::default())
        .manage(diary::Memory::default())
        .manage(chatter::Chatter::default())
        .manage(words::Words::default())
        .manage(update::Updates::default())
        .manage(watch::Watch::default())
        .invoke_handler(commands::handler())
        .setup(|app| {
            // No icon in the Dock: the mascot is the app.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            app.manage(App {
                server: std::env::var("ANONE_SERVER_URL").unwrap_or_else(|_| SERVER.into()),
                profile: profile_of(std::env::var("ANONE_PROFILE").ok(), app.path().app_config_dir().ok()),
                session: Mutex::default(),
                newborn: Mutex::default(),
                drafts: Mutex::default(),
                chat_with: Mutex::default(),
                menu_of: Mutex::default(),
                indoors_at: Mutex::default(),
                heights: Mutex::default(),
                tries: Mutex::default(),
                unreadable: AtomicBool::default(),
                drawn_simply: AtomicBool::default(),
                lock: Mutex::default(),
            });
            let handle = app.handle().clone();
            if !handle.state::<App>().is_alone(&handle) {
                eprintln!("anone is running already");
                std::process::exit(0);
            }
            log::open(&handle);
            menu::create(&handle)?;
            stage::create(&handle)?;
            menu::check_roams(&handle);
            diary::start(&handle);
            words::start(&handle);
            watch::start(&handle);
            update::start(&handle);
            tauri::async_runtime::spawn(async move { handle.state::<App>().open(&handle).await });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|_, event| match event {
            // Closing the last window is not quitting. `quit` exits with a code.
            RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            RunEvent::Exit => {
                stage::close();
                #[cfg(target_os = "linux")]
                anone_stage::desktop::leave();
            }
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_is_the_one_asked_for_or_else_the_one_in_the_file() {
        let folder = std::env::temp_dir().join(Uuid::new_v4().to_string());
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(profile_of(None, None), "default");
        assert_eq!(profile_of(None, Some(folder.clone())), "default");
        std::fs::write(folder.join("profile"), "home\n").unwrap();
        assert_eq!(profile_of(None, Some(folder.clone())), "home");
        assert_eq!(profile_of(Some("aki".into()), Some(folder.clone())), "aki");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
