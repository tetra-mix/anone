use tauri::{
    AppHandle, Emitter, LogicalPosition, Manager, PhysicalPosition, Position, WebviewUrl, WebviewWindowBuilder,
};
use uuid::Uuid;

use crate::{
    App,
    stage::{self, Around},
};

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
    stage::heed(app, Some(mascot));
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
    if let Some(position) = stage::around(app).map(beside) {
        window.set_position(position)?;
    }
    window.show()?;
    window.set_focus()
}

/// Next to the mascots: above, below, left or right, wherever there is room.
fn beside(Around { window: at, area, units }: Around) -> Position {
    let (width, height, gap) = (CHAT.0 * units, CHAT.1 * units, GAP * units);
    // The furthest places at which the chat is still whole.
    let (right, bottom) = (area.x + area.width - width, area.y + area.height - height);
    let x = (at.x + at.width - width).min(right).max(area.x);
    let y = (at.y + at.height - height).min(bottom).max(area.y);

    let places =
        [(x, at.y - height - gap), (x, at.y + at.height + gap), (at.x - width - gap, y), (at.x + at.width + gap, y)];
    let fits = |&(x, y): &(f64, f64)| (area.x..=right).contains(&x) && (area.y..=bottom).contains(&y);
    let (x, y) = places.into_iter().find(fits).unwrap_or((x, y));
    // As the system counts. See `Frame`.
    if cfg!(target_os = "windows") {
        PhysicalPosition::new(x as i32, y as i32).into()
    } else {
        LogicalPosition::new(x, y).into()
    }
}
