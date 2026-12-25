#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod credentials;
mod menu;
mod newborn;
mod stage;
mod wardrobe;
mod windows;

use anone_core::{Api, Engine, View, types::Account};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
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
    pub cradle: Mutex<Option<newborn::Cradle>>,
    pub drafts: Mutex<HashMap<Uuid, String>>,
    pub chat_with: Mutex<Option<Uuid>>,
    /// In logical pixels, as its content needs it.
    pub bubble_height: Mutex<f64>,
}

struct Session {
    engine: Arc<Engine>,
    saved: bool,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    signed_in: bool,
    saved: bool,
    newborn: Option<newborn::Newborn>,
    #[serde(flatten)]
    view: View,
}

impl App {
    pub fn engine(&self) -> Option<Arc<Engine>> {
        self.session.lock().unwrap().as_ref().map(|s| s.engine.clone())
    }

    pub fn snapshot(&self) -> Snapshot {
        match &*self.session.lock().unwrap() {
            Some(session) => Snapshot {
                signed_in: true,
                saved: session.saved,
                newborn: None,
                view: session.engine.view().borrow().clone(),
            },
            None => {
                let newborn = self.cradle.lock().unwrap().as_ref().map(|cradle| cradle.newborn.clone());
                Snapshot { newborn, ..Snapshot::default() }
            }
        }
    }

    pub fn begin(&self, handle: &AppHandle, account: &Account, saved: bool) {
        let api = Api::new(&self.server, &account.token);
        let engine = Arc::new(Engine::start(api, stage::WindowStage::new(handle.clone())));
        let mut view = engine.view();
        *self.session.lock().unwrap() = Some(Session { engine, saved });

        let handle = handle.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let app = handle.state::<App>();
                menu::update(&handle, &view.borrow_and_update());
                let _ = handle.emit("snapshot", app.snapshot());
                if view.changed().await.is_err() {
                    return;
                }
            }
        });
    }

    pub async fn sign_out(&self, handle: &AppHandle) {
        self.leave().await;
        credentials::forget(&self.profile).await;
        self.drafts.lock().unwrap().clear();
        let _ = handle.emit("snapshot", self.snapshot());
    }

    async fn leave(&self) {
        let session = self.session.lock().unwrap().take();
        if let Some(session) = session {
            session.engine.stop().await;
        }
    }
}

pub fn quit(handle: &AppHandle) {
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        handle.state::<App>().leave().await;
        handle.exit(0);
    });
}

fn main() {
    let app = App {
        server: std::env::var("ANONE_SERVER_URL").unwrap_or_else(|_| SERVER.into()),
        profile: std::env::var("ANONE_PROFILE").unwrap_or_else(|_| "default".into()),
        session: Mutex::default(),
        cradle: Mutex::default(),
        drafts: Mutex::default(),
        chat_with: Mutex::default(),
        bubble_height: Mutex::new(60.0),
    };
    tauri::Builder::default()
        .manage(app)
        .manage(stage::Shared::default())
        .invoke_handler(commands::handler())
        .setup(|app| {
            // No icon in the Dock: the mascot is the app.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle().clone();
            menu::create(&handle)?;
            stage::create(&handle)?;
            menu::check_roams(&handle);
            tauri::async_runtime::spawn(async move {
                let app = handle.state::<App>();
                match credentials::load(&app.profile).await {
                    Some(account) => {
                        app.begin(&handle, &account, true);
                        newborn::forget(&handle).await;
                    }
                    None => {
                        newborn::resume(&handle).await;
                        let _ = windows::open_home(&handle);
                    }
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|_, event| match event {
            // Closing the last window is not quitting. `quit` exits with a code.
            RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            RunEvent::Exit => stage::close(),
            _ => {}
        });
}
