use serde::Serialize;
use std::{sync::Mutex, time::Duration};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Position, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tokio::time::sleep;
use uuid::Uuid;

use crate::{
    App,
    stage::{self, Around, Feet},
};

const BUBBLE_WIDTH: f64 = 300.0;
const BUBBLE_HEIGHT: f64 = 320.0;
const GAP: f64 = 8.0;

/// The home, or as long as nobody lives here the window where the person makes their mascot.
pub fn open_home(app: &AppHandle) -> tauri::Result<()> {
    if app.state::<App>().engine().is_none() {
        return open_setup(app);
    }
    if let Some(window) = app.get_webview_window("home") {
        window.unminimize()?;
        return window.set_focus();
    }
    let window = WebviewWindowBuilder::new(app, "home", WebviewUrl::default())
        .title("anoneの家")
        .inner_size(620.0, 640.0)
        .min_inner_size(420.0, 420.0)
        .center()
        .build()?;
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            stage::try_on(&handle, None);
        }
    });
    window.set_focus()
}

/// What is in it is laid out for this size, see src/setup.
const SETUP: (f64, f64) = (900.0, 650.0);
/// Where the feet of the mascot are in it at the end.
const FEET: (f64, f64) = (450.0, 296.0);

fn open_setup(app: &AppHandle) -> tauri::Result<()> {
    // Its home has nobody in it any more.
    if let Some(home) = app.get_webview_window("home") {
        home.close()?;
    }
    if let Some(window) = app.get_webview_window("setup") {
        window.unminimize()?;
        return window.set_focus();
    }
    set_in_dock(app, true);
    let window = WebviewWindowBuilder::new(app, "setup", WebviewUrl::default())
        .title("anone")
        .inner_size(SETUP.0, SETUP.1)
        .resizable(false)
        .maximizable(false)
        .center();
    // The page goes up to the top of the window, as in the assistants of the system.
    #[cfg(target_os = "macos")]
    let window = window.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    let window = window.build()?;
    #[cfg(feature = "ambit")]
    window.on_window_event(|event| {
        if let WindowEvent::Destroyed = event {
            crate::theater::close();
        }
    });
    window.set_focus()
}

/// The mascot goes to the desktop, and comes down from where it was in the window where it was made.
pub async fn let_out(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("setup")
        && let (Ok(at), Ok(scale)) = (window.inner_position(), window.scale_factor())
    {
        // As the system counts. See `Frame`.
        let (pixel, unit) = if cfg!(target_os = "windows") { (1.0, scale) } else { (1.0 / scale, 1.0) };
        let feet = |at: i32, feet: f64| f64::from(at) * pixel + feet * unit;
        stage::comes_from(app, (feet(at.x, FEET.0), feet(at.y, FEET.1)));
    }
    // What it was drawn with is not needed any more.
    #[cfg(feature = "ambit")]
    {
        let (tell, told) = tokio::sync::oneshot::channel();
        let _ = app.run_on_main_thread(move || {
            crate::theater::close();
            let _ = tell.send(());
        });
        let _ = told.await;
    }
}

/// Until the mascot is to be seen on the desktop, the window keeps the last picture of it. Nobody is gone for a moment.
pub fn close_setup(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("setup") {
        let _ = window.destroy();
    }
}

/// While the mascot is made, the app is a window like those of other apps. After that the mascot is the app.
pub fn set_in_dock(app: &AppHandle, is_in: bool) {
    #[cfg(target_os = "macos")]
    {
        use tauri::ActivationPolicy::{Accessory, Regular};
        let _ = app.set_activation_policy(if is_in { Regular } else { Accessory });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, is_in);
}

/// The bubble that the person writes in. There is one, and talking to the other mascot takes it over.
pub fn open_bubble(app: &AppHandle, mascot: Uuid) -> tauri::Result<()> {
    *app.state::<App>().chat_with.lock().unwrap() = Some(mascot);
    stage::heed(app, Some(mascot));
    stage::set_writing(app, true);
    if let Some(engine) = app.state::<App>().engine() {
        tauri::async_runtime::spawn(async move { engine.attend(mascot).await });
    }
    app.emit("chat", mascot)?;
    if let Some(window) = app.get_webview_window("bubble") {
        place_bubble(app);
        return window.set_focus();
    }
    let window = WebviewWindowBuilder::new(app, "bubble", WebviewUrl::default())
        .title("anone")
        .inner_size(BUBBLE_WIDTH, 60.0)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .build()?;
    let handle = app.clone();
    let known = Mutex::new(PhysicalSize::default());
    window.on_window_event(move |event| match event {
        // The person has turned to something else. What they wrote is kept.
        WindowEvent::Focused(false) => {
            if let Some(window) = handle.get_webview_window("bubble") {
                let _ = window.close();
            }
        }
        // Its place depends on its size, which the system changes a little later.
        // GTK reports a size again and again, also after a move.
        WindowEvent::Resized(size) => {
            if std::mem::replace(&mut *known.lock().unwrap(), *size) != *size {
                place_bubble(&handle);
            }
        }
        WindowEvent::Destroyed => {
            stage::heed(&handle, None);
            stage::set_writing(&handle, false);
        }
        _ => {}
    });
    Ok(())
}

/// Fits the bubble around what is in it, and shows it.
pub fn fit_bubble(app: &AppHandle, height: f64) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window("bubble") else { return Ok(()) };
    let height = height.clamp(40.0, BUBBLE_HEIGHT);
    *app.state::<App>().bubble_height.lock().unwrap() = height;
    // GTK does not let a window that cannot be resized shrink by itself.
    window.set_size(LogicalSize::new(BUBBLE_WIDTH, height))?;
    place_bubble(app);
    if !window.is_visible()? {
        window.show()?;
        tauri::async_runtime::spawn(focus(window));
    }
    Ok(())
}

/// The window managers of Linux do not hear of the focus before the window is really there.
async fn focus(window: WebviewWindow) {
    for _ in 0..10 {
        let _ = window.set_focus();
        sleep(Duration::from_millis(50)).await;
        if window.is_focused().unwrap_or(true) {
            return;
        }
    }
}

/// Puts the bubble next to the mascot it is for. Call it again when that has moved.
pub fn place_bubble(app: &AppHandle) {
    let state = app.state::<App>();
    let mascot = *state.chat_with.lock().unwrap();
    let height = *state.bubble_height.lock().unwrap();
    let (Some(window), Some(around)) = (app.get_webview_window("bubble"), stage::around(app)) else { return };
    let feet = stage::feet(app, mascot);
    let ((x, y), side) = beside(around, feet, height);
    let mascot = (around.window.x - x) / around.units + feet.center;
    // As the system counts. See `Frame`.
    let position: Position = if cfg!(target_os = "windows") {
        PhysicalPosition::new(x as i32, y as i32).into()
    } else {
        LogicalPosition::new(x, y).into()
    };
    let _ = window.set_position(position);
    let _ = window.emit("tail", Tail { side, at: mascot.clamp(24.0, BUBBLE_WIDTH - 24.0) });
}

/// Where the bubble points to the mascot.
#[derive(Clone, Copy, Serialize)]
struct Tail {
    side: Side,
    /// From the left of the bubble in logical pixels, for the one above.
    at: f64,
}

/// Where the mascot is from the bubble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Side {
    Above,
    Left,
    Right,
}

/// Below the feet if there is room, and otherwise beside the mascots, level with their feet.
fn beside(Around { window: at, area, units }: Around, feet: Feet, height: f64) -> ((f64, f64), Side) {
    let (width, height, gap) = (BUBBLE_WIDTH * units, height * units, GAP * units);
    let (end, bottom) = (area.x + area.width - width, area.y + area.height - height);
    let below = at.y + at.height;
    if below <= bottom {
        let x = at.x + feet.center * units - width / 2.0;
        return ((x.min(end).max(area.x), below), Side::Above);
    }
    let y = (at.y + at.height - height).min(bottom).max(area.y);
    let left = at.x + feet.left * units - width - gap;
    if left >= area.x {
        ((left, y), Side::Right)
    } else {
        (((at.x + feet.right * units + gap).min(end).max(area.x), y), Side::Left)
    }
}

/// What the mascot remembers. Without one there is the home, where it all begins.
pub fn open_diary(app: &AppHandle) -> tauri::Result<()> {
    if app.state::<App>().mascot().is_none() {
        return open_home(app);
    }
    if let Some(window) = app.get_webview_window("diary") {
        window.unminimize()?;
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, "diary", WebviewUrl::default())
        .title("日記")
        .inner_size(920.0, 660.0)
        .min_inner_size(900.0, 640.0)
        .center()
        .build()?
        .set_focus()
}

/// What was said before, to read.
pub fn open_history(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("history") {
        window.unminimize()?;
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, "history", WebviewUrl::default())
        .title("前の話")
        .inner_size(360.0, 520.0)
        .min_inner_size(300.0, 320.0)
        .center()
        .build()?
        .set_focus()
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_stage::Frame;

    #[test]
    fn the_bubble_stays_on_the_screen_and_off_the_mascots() {
        let area = Frame { x: 0.0, y: 0.0, width: 1000.0, height: 800.0 };
        let feet = Feet { left: 172.0, right: 322.0, center: 247.0 };
        let at = |x, y| Around { window: Frame { x, y, width: 330.0, height: 280.0 }, area, units: 1.0 };
        assert_eq!(beside(at(400.0, 200.0), feet, 80.0), ((497.0, 480.0), Side::Above));
        assert_eq!(beside(at(670.0, 200.0), feet, 80.0), ((700.0, 480.0), Side::Above));
        assert_eq!(beside(at(670.0, 520.0), feet, 80.0), ((534.0, 720.0), Side::Right));
        assert_eq!(beside(at(0.0, 520.0), feet, 80.0), ((330.0, 720.0), Side::Left));
    }
}
