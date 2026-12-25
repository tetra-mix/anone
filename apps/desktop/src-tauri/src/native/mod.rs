//! Draws the mascots with Ambit, right behind the web view of the stage and in the same window. The web view goes on showing
//! names, pins and messages, and takes the clicks.

mod cast;
#[cfg_attr(target_os = "linux", path = "screen_linux.rs")]
#[cfg_attr(target_os = "macos", path = "screen_macos.rs")]
mod screen;

use ambit::{Error, Rect, Renderer};
use anone_core::{Place, Scene};
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::{sync::oneshot, time::sleep};

use crate::stage::Shared;
use cast::Cast;
use screen::Screen;

const IDLE: Duration = Duration::from_millis(66);
const LIVELY: Duration = Duration::from_millis(33);
/// How long the rate stays up after something has changed.
const LIVELY_FOR: Duration = Duration::from_secs(3);
/// How often to look whether something is still in front of the mascots.
const COVERED: Duration = Duration::from_millis(200);
/// Between two attempts, after the renderer has failed.
const RETRY: Duration = Duration::from_secs(1);
/// After so many failures in a row the web view draws instead.
const ATTEMPTS: u32 = 3;

/// The square a mascot is drawn in, in logical pixels of the window.
const SIDE: f64 = 166.0;
const TOP: f64 = 46.0;
const fn left(place: Place) -> f64 {
    match place {
        Place::Own => 164.0,
        Place::Guest => 0.0,
    }
}

thread_local! {
    /// Only on the main thread, where the renderer has to stay.
    static PICTURE: RefCell<Option<Picture>> = const { RefCell::new(None) };
}

struct Picture {
    cast: Cast,
    screen: Screen,
    /// What the cast was last given.
    scene: Option<Scene>,
    drawn: Option<Instant>,
    lively_until: Instant,
}

/// Draws from now on, for as long as the app runs.
pub fn start(app: &AppHandle) {
    app.state::<Shared>().native.store(true, Ordering::Relaxed);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut failures = 0;
        loop {
            let (tell, told) = oneshot::channel();
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let _ = tell.send(tick(&handle));
            });
            let pause = match told.await {
                Ok(Ok(pause)) => {
                    failures = 0;
                    pause
                }
                Ok(Err(error)) => {
                    eprintln!("the mascots could not be drawn: {error}");
                    failures += 1;
                    if failures == ATTEMPTS {
                        app.state::<Shared>().native.store(false, Ordering::Relaxed);
                        let _ = app.emit_to("stage", "native", false);
                        return;
                    }
                    sleep(RETRY).await;
                    continue;
                }
                // The app is closing.
                Err(_) => return,
            };
            let shared = app.state::<Shared>();
            match pause {
                Some(pause) => tokio::select! {
                    () = sleep(pause) => {}
                    () = shared.changed.notified() => {}
                },
                None => shared.changed.notified().await,
            }
        }
    });
}

/// Lets go of the GPU. Call it on the main thread before the app ends.
pub fn stop() {
    PICTURE.take();
}

/// Draws one picture. Says when the next one is due: never, while nobody can see it.
fn tick(app: &AppHandle) -> Result<Option<Duration>, Error> {
    PICTURE.with_borrow_mut(|picture| {
        let Some(window) = app.get_webview_window("stage") else { return Ok(None) };
        let result = match picture {
            Some(picture) => picture.draw(app),
            None => Picture::new(app, &window).and_then(|new| picture.insert(new).draw(app)),
        };
        if result.is_err() {
            // Whatever it was, a new one starts from a known state.
            *picture = None;
        }
        result
    })
}

impl Picture {
    fn new(app: &AppHandle, window: &WebviewWindow) -> Result<Self, Error> {
        let (screen, surface) = Screen::new(window)?;
        let cast = Cast::new(Renderer::new(surface, &catalog(app)?)?);
        Ok(Self { cast, screen, scene: None, drawn: None, lively_until: Instant::now() })
    }

    fn draw(&mut self, app: &AppHandle) -> Result<Option<Duration>, Error> {
        let shared = app.state::<Shared>();
        let now = Instant::now();
        let scene = shared.scene.lock().unwrap().clone();
        if self.scene.as_ref() != Some(&scene) {
            self.cast.set(&scene, screen::reduced_motion(), now)?;
            self.scene = Some(scene);
            self.lively_until = now + LIVELY_FOR;
        }
        let wanted = shared.is_visible() && self.scene.as_ref().is_some_and(|scene| !scene.actors.is_empty());
        if !wanted || !self.screen.is_seen() {
            // Or the old picture would be there for a moment when the window comes back.
            self.screen.clear();
            self.drawn = None;
            return Ok(wanted.then_some(COVERED));
        }

        let (width, height, scale) = self.screen.size();
        self.cast.renderer().resize(width, height)?;
        let place = |place| {
            let edge = |at: f64| (at * scale).round() as i32;
            let (x, y) = (edge(left(place)), edge(TOP));
            Rect { x, y, width: edge(left(place) + SIDE) - x, height: edge(TOP + SIDE) - y }
        };
        let step = self.drawn.map_or(Duration::ZERO, |drawn| now - drawn);
        match self.cast.draw(place, step, now) {
            Ok(()) => self.screen.show(self.cast.renderer())?,
            Err(Error::NoTarget) => {}
            Err(error) => return Err(error),
        }
        self.drawn = Some(now);
        Ok(Some(if now < self.lively_until { LIVELY } else { IDLE }))
    }
}

fn catalog(app: &AppHandle) -> Result<PathBuf, Error> {
    if cfg!(debug_assertions) {
        return Ok(ambit::DEV_CATALOG.into());
    }
    let resources = app.path().resource_dir().map_err(|e| Error::Refused(e.to_string()))?;
    Ok(resources.join("3Dmodels/catalog.json"))
}
