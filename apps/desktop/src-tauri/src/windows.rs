use anone_core::Place;
use anone_stage::Frame;
use serde::Serialize;
use std::{sync::Mutex, time::Duration};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Position, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tokio::time::sleep;
use uuid::Uuid;

use crate::{
    App, gift,
    stage::{self, Around, Feet},
    words,
};

const BUBBLE_WIDTH: f64 = 300.0;
const BUBBLE_HEIGHT: f64 = 320.0;
const MENU_HEIGHT: f64 = 520.0;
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
        .inner_size(SIZE.0, SIZE.1)
        .resizable(false)
        .maximizable(false)
        .center();
    let window = without_title(window).build()?;
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        // Nobody is gone for a moment: the window stays until they are on the desktop.
        WindowEvent::CloseRequested { api, .. } => {
            if stage::go_out(&handle, on_desktop(&handle, "home", FEET), true) {
                api.prevent_close();
            }
        }
        WindowEvent::Destroyed => {
            stage::go_out(&handle, None, false);
            #[cfg(feature = "ambit")]
            crate::theater::close();
        }
        _ => {}
    });
    window.set_focus()
}

pub fn close_home(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("home") {
        let _ = window.destroy();
    }
}

/// What is in the two windows with mascots in them is laid out for this size, see src/setup and src/home.
const SIZE: (f64, f64) = (900.0, 650.0);
/// Where the feet of the mascot are at the end of the setup, and in its home.
const SETUP_FEET: (f64, f64) = (450.0, 296.0);
const FEET: (f64, f64) = (222.0, 452.0);

/// The page goes up to the top of the window, as in the assistants of the system.
fn without_title<'a>(
    window: WebviewWindowBuilder<'a, tauri::Wry, AppHandle>,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    #[cfg(target_os = "macos")]
    let window = window.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    window
}

/// Where a point of a window is on the desktop, as the system counts. See `Frame`.
fn on_desktop(app: &AppHandle, window: &str, (x, y): (f64, f64)) -> Option<(f64, f64)> {
    let window = app.get_webview_window(window)?;
    if window.is_minimized().unwrap_or(false) {
        return None;
    }
    #[cfg(target_os = "linux")]
    if anone_stage::desktop::is_ours_to_put() {
        // Wayland does not tell an app where its windows are. The desktop may, with what is around the page: its title is above.
        let frame = anone_stage::desktop::own_window(&window.title().ok()?)?;
        return Some((frame.x + (frame.width - SIZE.0) / 2.0 + x, frame.y + frame.height - SIZE.1 + y));
    }
    let (at, scale) = (window.inner_position().ok()?, window.scale_factor().ok()?);
    let (pixel, unit) = measure(scale);
    Some((f64::from(at.x) * pixel + x * unit, f64::from(at.y) * pixel + y * unit))
}

/// How much of a `Frame` a physical and a logical pixel are.
fn measure(scale: f64) -> (f64, f64) {
    if cfg!(target_os = "windows") { (1.0, scale) } else { (1.0 / scale, 1.0) }
}

fn open_setup(app: &AppHandle) -> tauri::Result<()> {
    // Its home has nobody in it any more.
    if let Some(home) = app.get_webview_window("home") {
        home.destroy()?;
    }
    if let Some(window) = app.get_webview_window("setup") {
        window.unminimize()?;
        return window.set_focus();
    }
    set_in_dock(app, true);
    let window = WebviewWindowBuilder::new(app, "setup", WebviewUrl::default())
        .title("anone")
        .inner_size(SIZE.0, SIZE.1)
        .resizable(false)
        .maximizable(false)
        .center();
    let window = without_title(window).build()?;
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
    if let Some(feet) = on_desktop(app, "setup", SETUP_FEET) {
        stage::comes_from(app, feet);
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
    words::get_ready(app);
    *app.state::<App>().chat_with.lock().unwrap() = Some(mascot);
    // There is room for one. The other comes back after this.
    close_gift(app)?;
    if let Some(menu) = app.get_webview_window("menu") {
        menu.destroy()?;
    }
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
    beside_mascot(app, "bubble", place_bubble)
}

/// What there is to do with a mascot, or with what it has left here. Asking for it once more puts it away.
pub fn open_menu(app: &AppHandle, mascot: Option<Uuid>) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("menu") {
        return window.close();
    }
    *app.state::<App>().menu_of.lock().unwrap() = mascot;
    if let Some(bubble) = app.get_webview_window("bubble") {
        bubble.destroy()?;
    }
    close_gift(app)?;
    stage::heed(app, mascot);
    // It stays where it is meanwhile.
    stage::set_writing(app, true);
    beside_mascot(app, "menu", place_menu)
}

/// A window beside a mascot, which has the keyboard, and goes as soon as the person turns to something else.
fn beside_mascot(app: &AppHandle, label: &'static str, place: fn(&AppHandle)) -> tauri::Result<()> {
    let window = frameless(app, label).build()?;
    float(&window, true);
    let handle = app.clone();
    let places = app.clone();
    window.on_window_event(on_new_size(move || place(&places)));
    window.on_window_event(move |event| match event {
        // What they wrote is kept.
        WindowEvent::Focused(false) => {
            if let Some(window) = handle.get_webview_window(label) {
                tauri::async_runtime::spawn(close_if_left(window));
            }
        }
        // One may have taken the place of the other.
        WindowEvent::Destroyed => {
            let other = if label == "menu" { "bubble" } else { "menu" };
            if handle.get_webview_window(other).is_none() {
                stage::heed(&handle, None);
                stage::set_writing(&handle, false);
            }
        }
        _ => {}
    });
    Ok(())
}

/// The place of a window beside a mascot depends on its size, which the system changes a little later.
fn on_new_size(place: impl Fn() + Send + 'static) -> impl Fn(&WindowEvent) + Send + 'static {
    let known = Mutex::new(PhysicalSize::default());
    move |event| {
        // GTK reports a size again and again, also after a move.
        if let WindowEvent::Resized(size) = event
            && std::mem::replace(&mut *known.lock().unwrap(), *size) != *size
        {
            place();
        }
    }
}

/// On Windows the focus goes to and fro between the window and the page in it, also while nothing is to be seen yet. So that
/// it is gone for a moment does not mean that the person has turned to something else.
async fn close_if_left(window: WebviewWindow) {
    #[cfg(target_os = "windows")]
    {
        const SETTLES: Duration = Duration::from_millis(50);
        sleep(SETTLES).await;
        if !window.is_visible().unwrap_or(false) || has_keyboard(&window) {
            return;
        }
    }
    let _ = window.close();
}

/// Whether what the person types goes to this window.
#[cfg(target_os = "windows")]
fn has_keyboard(window: &WebviewWindow) -> bool {
    // Tauri only knows whether the window has the focus itself, and it gives that to the page.
    // SAFETY: it only asks.
    let front = unsafe { ::windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    window.hwnd().is_ok_and(|window| window.0 == front.0)
}

#[cfg(not(target_os = "windows"))]
fn has_keyboard(window: &WebviewWindow) -> bool {
    window.is_focused().unwrap_or(true)
}

/// Not to be seen before something is in it. See `fit_bubble`.
fn frameless<'a>(app: &'a AppHandle, label: &str) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::default())
        .title("anone")
        .inner_size(BUBBLE_WIDTH, 60.0)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
}

/// Where only the desktop itself puts windows somewhere, it is told that this is one for it. Before the window is to be seen.
fn float(window: &WebviewWindow, takes_keys: bool) {
    #[cfg(target_os = "linux")]
    if anone_stage::desktop::is_ours_to_put() {
        let floats = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(window) = floats.gtk_window() {
                anone_stage::desktop::float(&window, takes_keys);
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (window, takes_keys);
}

fn resize(window: &WebviewWindow, height: f64) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    if anone_stage::desktop::is_ours_to_put() {
        let fits = window.clone();
        return window.run_on_main_thread(move || {
            if let Ok(window) = fits.gtk_window() {
                anone_stage::desktop::resize(&window, BUBBLE_WIDTH as i32, height.ceil() as i32);
            }
        });
    }
    window.set_size(LogicalSize::new(BUBBLE_WIDTH, height))
}

/// As the system counts. See `Frame`.
fn put(window: &WebviewWindow, x: f64, y: f64) {
    #[cfg(target_os = "linux")]
    if anone_stage::desktop::is_ours_to_put() {
        let moves = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(window) = moves.gtk_window() {
                anone_stage::desktop::put(&window, x, y);
            }
        });
        return;
    }
    let position: Position = if cfg!(target_os = "windows") {
        PhysicalPosition::new(x as i32, y as i32).into()
    } else {
        LogicalPosition::new(x, y).into()
    };
    let _ = window.set_position(position);
}

/// The same in the window of the home, where the page knows who is where.
pub fn talk_indoors(app: &AppHandle, mascot: Uuid, feet: (f64, f64)) -> tauri::Result<()> {
    *app.state::<App>().indoors_at.lock().unwrap() = Some(feet);
    open_bubble(app, mascot)
}

/// What the bubble opens next to, when that is in the window of the home.
fn around_indoors(app: &AppHandle) -> Option<(Around, Feet)> {
    /// The name or the shadow is below the feet.
    const BELOW: f64 = 30.0;
    const HALF: f64 = 130.0;
    const HEIGHT: f64 = 200.0;
    if !stage::is_indoors(app) {
        return None;
    }
    let (x, y) = app.state::<App>().indoors_at.lock().unwrap().unwrap_or(FEET);
    let (x, y) = on_desktop(app, "home", (x - HALF, y + BELOW - HEIGHT))?;
    let monitor = app.get_webview_window("home")?.current_monitor().ok()??;
    let (pixel, units) = measure(monitor.scale_factor());
    let free = monitor.work_area();
    let area = Frame {
        x: f64::from(free.position.x) * pixel,
        y: f64::from(free.position.y) * pixel,
        width: f64::from(free.size.width) * pixel,
        height: f64::from(free.size.height) * pixel,
    };
    let window = Frame { x, y, width: 2.0 * HALF * units, height: HEIGHT * units };
    Some((Around { window, area, units }, Feet { left: 0.0, right: 2.0 * HALF, center: HALF }))
}

/// Fits one of the windows beside the mascots around what is in it, and shows it.
pub fn fit_bubble(window: &WebviewWindow, height: f64) -> tauri::Result<()> {
    let app = window.app_handle();
    let height = height.clamp(40.0, if window.label() == "menu" { MENU_HEIGHT } else { BUBBLE_HEIGHT });
    app.state::<App>().heights.lock().unwrap().insert(window.label().into(), height);
    // GTK does not let a window that cannot be resized shrink by itself.
    resize(window, height)?;
    let takes_keys = window.label() != "gift";
    match window.label() {
        "menu" => place_menu(app),
        "gift" => place_gift(app),
        _ => place_bubble(app),
    }
    if !window.is_visible()? {
        window.show()?;
        if takes_keys {
            tauri::async_runtime::spawn(focus(window.clone()));
        }
    }
    Ok(())
}

/// Something new that the mascot has, or a newer version of the app, beside it. It goes along with the mascot, and the
/// person goes on with what they do.
pub fn open_gift(app: &AppHandle) -> tauri::Result<()> {
    if !gift::has_room(app) {
        return close_gift(app);
    }
    if app.get_webview_window("gift").is_some() {
        return Ok(());
    }
    let window = frameless(app, "gift")
        .focused(false)
        .focusable(false)
        // On macOS the first click would only wake the window up.
        .accept_first_mouse(true)
        .build()?;
    float(&window, false);
    let handle = app.clone();
    window.on_window_event(on_new_size(move || place_gift(&handle)));
    Ok(())
}

pub fn close_gift(app: &AppHandle) -> tauri::Result<()> {
    app.get_webview_window("gift").map_or(Ok(()), |window| window.destroy())
}

/// Takes it away as soon as the mascot is gone. It comes back with it.
pub fn hide_gift(app: &AppHandle) {
    if app.get_webview_window("gift").is_some() && !gift::has_room(app) {
        let _ = close_gift(app);
    }
}

pub fn place_gift(app: &AppHandle) {
    if let Some(around) = stage::around(app) {
        place(app, "gift", around, stage::feet(app, stage::mascot_at(app, Place::Own)));
    }
}

/// The window managers of Linux do not hear of the focus before the window is really there.
async fn focus(window: WebviewWindow) {
    for _ in 0..10 {
        let _ = window.set_focus();
        sleep(Duration::from_millis(50)).await;
        if has_keyboard(&window) {
            return;
        }
    }
    #[cfg(target_os = "linux")]
    {
        let insists = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(window) = insists.gtk_window() {
                anone_stage::desktop::insist(&window);
            }
        });
    }
}

/// Puts the bubble next to the mascot it is for. Call it again when that has moved.
pub fn place_bubble(app: &AppHandle) {
    let mascot = *app.state::<App>().chat_with.lock().unwrap();
    let beside_whom = around_indoors(app).or_else(|| Some((stage::around(app)?, stage::feet(app, mascot))));
    if let Some((around, feet)) = beside_whom {
        place(app, "bubble", around, feet);
    }
}

pub fn place_menu(app: &AppHandle) {
    if let Some(around) = stage::around(app) {
        let mascot = *app.state::<App>().menu_of.lock().unwrap();
        place(app, "menu", around, stage::feet(app, mascot));
    }
}

fn place(app: &AppHandle, label: &str, around: Around, feet: Feet) {
    let Some(window) = app.get_webview_window(label) else { return };
    let height = app.state::<App>().heights.lock().unwrap().get(label).copied().unwrap_or(60.0);
    let ((x, y), side) = beside(around, feet, height);
    let mascot = (around.window.x - x) / around.units + feet.center;
    put(&window, x, y);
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
