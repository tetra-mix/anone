//! Opens a page again when the process that WebKit shows it with has broken down. Its window stays there with the last picture
//! of it otherwise, and does nothing any more.

use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use tauri::{
    Webview, Wry,
    plugin::{Builder, TauriPlugin},
};
use webkit2gtk::{WebProcessTerminationReason, WebViewExt};

use crate::log;

/// A page that breaks down again within that time would do so for ever.
const SOON: Duration = Duration::from_secs(10);

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("revive").on_webview_ready(watch).build()
}

fn watch(webview: Webview) {
    let label = webview.label().to_owned();
    let watched = webview.with_webview(move |page| {
        let last = Cell::new(None::<Instant>);
        page.inner().connect_web_process_terminated(move |page, reason| {
            // Otherwise the app has ended it.
            if !matches!(
                reason,
                WebProcessTerminationReason::Crashed | WebProcessTerminationReason::ExceededMemoryLimit
            ) {
                return;
            }
            log::note(&format!("the page of {label} broke down"));
            if last.replace(Some(Instant::now())).is_none_or(|last| last.elapsed() > SOON) {
                page.reload();
            }
        });
    });
    if watched.is_err() {
        log::note("nobody looks after a page");
    }
}
