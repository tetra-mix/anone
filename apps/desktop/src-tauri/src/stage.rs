use anone_core::{Scene, Stage};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use tokio::sync::Notify;

use crate::App;

const SIZE: LogicalSize<f64> = LogicalSize::new(330.0, 230.0);
/// How often the pointer is looked for. The window cannot tell, because it lets the pointer through.
const LOOK_EVERY: Duration = Duration::from_millis(80);

#[derive(Default)]
pub struct Shared {
    pub scene: Mutex<Scene>,
    /// x, y, width and height of what takes clicks, in logical pixels of the window.
    pub hits: Mutex<Vec<[f64; 4]>>,
    put_away: AtomicBool,
    /// Whether Ambit draws the mascots, and not the web view.
    pub native: AtomicBool,
    /// Wakes who draws natively.
    pub changed: Notify,
    /// Where the person wants the window.
    position: Mutex<Option<PhysicalPosition<i32>>>,
}

impl Shared {
    pub fn is_visible(&self) -> bool {
        *self.scene.lock().unwrap() != Scene::default() && !self.put_away.load(Ordering::Relaxed)
    }
}

/// A transparent window with a web view, and with the feature `native` the picture of Ambit behind it. Both are only told
/// what to show and show it a moment later, which the margin of a lease covers.
pub struct WindowStage {
    app: AppHandle,
}

impl WindowStage {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl Stage for WindowStage {
    fn show(&mut self, scene: &Scene) {
        *self.app.state::<Shared>().scene.lock().unwrap() = scene.clone();
        let _ = self.app.emit_to("stage", "scene", scene);
        refresh(&self.app);
    }
}

/// Puts the mascots out of sight, or back. They stay where they are, and visits go on.
pub fn put_away(app: &AppHandle, away: bool) {
    app.state::<Shared>().put_away.store(away, Ordering::Relaxed);
    refresh(app);
}

fn refresh(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let Some(window) = app.get_webview_window("stage") else { return };
    if !shared.is_visible() {
        let _ = window.hide();
    } else if !window.is_visible().unwrap_or(false) {
        let _ = window.show();
        // Some window managers find a new place for a window that comes back.
        if let Some(position) = *shared.position.lock().unwrap() {
            let _ = window.set_position(position);
        }
    }
    shared.changed.notify_one();
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, "stage", WebviewUrl::default())
        .title("anone")
        .inner_size(SIZE.width, SIZE.height)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .accept_first_mouse(true)
        .visible_on_all_workspaces(true)
        .visible(false)
        .build()?;
    if let Some(position) = saved_position(app).filter(|p| is_on_screen(&window, *p)).or_else(|| corner(&window)) {
        window.set_position(position)?;
        *app.state::<Shared>().position.lock().unwrap() = Some(position);
    }
    tauri::async_runtime::spawn(watch(window));
    #[cfg(all(feature = "native", any(target_os = "linux", target_os = "macos")))]
    crate::native::start(app);
    Ok(())
}

/// Lets clicks through where there is no mascot, and remembers where the person put the window.
async fn watch(window: WebviewWindow) {
    let app = window.app_handle().clone();
    let shared = app.state::<Shared>();
    // What the window was last told. It may forget it while it is hidden.
    let mut through = None;
    let mut last = None;
    loop {
        tokio::time::sleep(LOOK_EVERY).await;
        if !window.is_visible().unwrap_or(false) {
            through = None;
            last = None;
            continue;
        }
        let Ok(position) = window.outer_position() else { continue };
        let moving = last != Some(position);
        last = Some(position);
        if moving {
            continue;
        }
        let known = shared.position.lock().unwrap().replace(position);
        if known != Some(position) {
            save_position(&app, position);
        }
        // Where the system does not tell, as on Wayland, the window takes all clicks.
        let (Ok(pointer), Ok(scale)) = (window.cursor_position(), window.scale_factor()) else { continue };
        let x = (pointer.x - f64::from(position.x)) / scale;
        let y = (pointer.y - f64::from(position.y)) / scale;
        let hit =
            shared.hits.lock().unwrap().iter().any(|[left, top, width, height]| {
                (*left..left + width).contains(&x) && (*top..top + height).contains(&y)
            });
        if through != Some(!hit) && window.set_ignore_cursor_events(!hit).is_ok() {
            through = Some(!hit);
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    x: i32,
    y: i32,
}

fn position_file(app: &AppHandle) -> Option<PathBuf> {
    // The profile comes from the environment, and must not lead out of the folder.
    let profile: String = app.state::<App>().profile.chars().filter(|c| c.is_alphanumeric()).collect();
    Some(app.path().app_config_dir().ok()?.join(format!("stage-{profile}.json")))
}

fn saved_position(app: &AppHandle) -> Option<PhysicalPosition<i32>> {
    let Saved { x, y } = serde_json::from_slice(&std::fs::read(position_file(app)?).ok()?).ok()?;
    Some(PhysicalPosition::new(x, y))
}

fn save_position(app: &AppHandle, PhysicalPosition { x, y }: PhysicalPosition<i32>) {
    let Some(file) = position_file(app) else { return };
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(file.parent().expect("it is in the config folder"))?;
        std::fs::write(&file, serde_json::to_vec(&Saved { x, y })?)
    };
    if let Err(error) = write() {
        eprintln!("the position was not saved: {error}");
    }
}

fn is_on_screen(window: &WebviewWindow, position: PhysicalPosition<i32>) -> bool {
    window.available_monitors().unwrap_or_default().iter().any(|monitor| {
        let size = SIZE.to_physical::<i32>(monitor.scale_factor());
        let area = monitor.work_area();
        let (right, bottom) = (area.position.x + area.size.width as i32, area.position.y + area.size.height as i32);
        position.x >= area.position.x
            && position.y >= area.position.y
            && position.x + size.width <= right
            && position.y + size.height <= bottom
    })
}

/// The bottom right of the main screen.
fn corner(window: &WebviewWindow) -> Option<PhysicalPosition<i32>> {
    let monitor = window.primary_monitor().ok()??;
    let size = SIZE.to_physical::<i32>(monitor.scale_factor());
    let area = monitor.work_area();
    Some(PhysicalPosition::new(
        area.position.x + area.size.width as i32 - size.width,
        area.position.y + area.size.height as i32 - size.height,
    ))
}
