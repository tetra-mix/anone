use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use uuid::Uuid;

use crate::App;

const CHAT: (f64, f64) = (340.0, 460.0);
const GAP: f64 = 8.0;

pub fn open_home(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("home") {
        window.unminimize()?;
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, "home", WebviewUrl::default())
        .title("anoneの家")
        .inner_size(620.0, 640.0)
        .min_inner_size(420.0, 420.0)
        .center()
        .build()?
        .set_focus()
}

/// There is one chat window. Talking to the other mascot takes it over.
pub fn open_chat(app: &AppHandle, mascot: Uuid) -> tauri::Result<()> {
    *app.state::<App>().chat_with.lock().unwrap() = Some(mascot);
    app.emit("chat", mascot)?;
    if let Some(window) = app.get_webview_window("chat") {
        return window.set_focus();
    }
    let window = WebviewWindowBuilder::new(app, "chat", WebviewUrl::default())
        .title("anone")
        .inner_size(CHAT.0, CHAT.1)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .build()?;
    if let Some(position) = app.get_webview_window("stage").and_then(|stage| beside(&stage)) {
        window.set_position(position)?;
    }
    window.show()?;
    window.set_focus()
}

/// Next to the mascots: above, below, left or right, wherever there is room.
fn beside(stage: &WebviewWindow) -> Option<PhysicalPosition<i32>> {
    let monitor = stage.current_monitor().ok()??;
    let scale = monitor.scale_factor();
    let px = |logical: f64| (logical * scale) as i32;
    let (at, size, area) = (stage.outer_position().ok()?, stage.outer_size().ok()?, monitor.work_area());
    let (width, height, gap) = (px(CHAT.0), px(CHAT.1), px(GAP));
    let (left, top) = (area.position.x, area.position.y);
    // The furthest places at which the chat is still whole.
    let (right, bottom) = (left + area.size.width as i32 - width, top + area.size.height as i32 - height);
    let x = (at.x + size.width as i32 - width).min(right).max(left);
    let y = (at.y + size.height as i32 - height).min(bottom).max(top);

    let places = [
        (x, at.y - height - gap),
        (x, at.y + size.height as i32 + gap),
        (at.x - width - gap, y),
        (at.x + size.width as i32 + gap, y),
    ];
    let fits = |(x, y): &(i32, i32)| (left..=right).contains(x) && (top..=bottom).contains(y);
    let (x, y) = places.into_iter().find(fits).unwrap_or((x, y));
    Some(PhysicalPosition::new(x, y))
}
