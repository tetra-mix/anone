//! Opens one window after the other, each as the one before it closes, and counts those that never go. See src/keep.rs, which
//! `KEEP=0` leaves out. Nothing is to be seen: `cargo run -p anone-desktop --example keep`

#[cfg(target_os = "macos")]
#[path = "../src/keep.rs"]
mod keep;

use std::{thread::sleep, time::Duration};
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

const ROUNDS: usize = 200;

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder =
        if std::env::var("KEEP").is_ok_and(|keep| keep == "0") { builder } else { builder.plugin(keep::plugin()) };
    builder
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let app = app.handle().clone();
            std::thread::spawn(move || {
                let mut refused = 0;
                let mut before: Option<tauri::WebviewWindow> = None;
                for round in 0..ROUNDS {
                    if let Some(before) = before.take() {
                        let _ = before.destroy();
                    }
                    let page = WebviewUrl::External("about:blank".parse().expect("it is an address"));
                    let window = WebviewWindowBuilder::new(&app, format!("w{round}"), page).visible(false).build();
                    refused += usize::from(window.is_err());
                    before = window.ok();
                    sleep(Duration::from_millis(20));
                }
                if let Some(before) = before {
                    let _ = before.destroy();
                }
                sleep(Duration::from_secs(2));
                let left = app.webview_windows().len();
                println!("{ROUNDS} windows: {left} never went, {refused} did not open");
                app.exit(i32::from(left > 0));
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|_, event| {
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}
