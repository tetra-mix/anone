use anone_core::{View, types::VisitState};
use tauri::{
    AppHandle, Manager, WebviewWindow, Wry,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};

use crate::{commands, quit, stage, windows};

/// The menu of the tray and of the mascots. Everything that ends a visit is here too, for when no window opens.
struct Items {
    menu: Menu<Wry>,
    recall: MenuItem<Wry>,
    dismiss: MenuItem<Wry>,
    put_away: CheckMenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let home = MenuItem::with_id(app, "home", "家を開く", true, None::<&str>)?;
    let recall = MenuItem::with_id(app, "recall", "呼び戻す", false, None::<&str>)?;
    let dismiss = MenuItem::with_id(app, "dismiss", "お客さんを帰してあげる", false, None::<&str>)?;
    let put_away = CheckMenuItem::with_id(app, "put_away", "画面から隠す", true, false, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "終了", true, None::<&str>)?;
    let line = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&home, &recall, &dismiss, &put_away, &line, &quit_item])?;

    app.on_menu_event(|app, event| match event.id().as_ref() {
        "home" => {
            let _ = windows::open_home(app);
        }
        "recall" => commands::end_visit(app, true),
        "dismiss" => commands::end_visit(app, false),
        "put_away" => {
            let away = app.state::<Items>().put_away.is_checked().unwrap_or(false);
            stage::put_away(app, away);
        }
        "quit" => quit(app),
        _ => {}
    });
    let tray = TrayIconBuilder::with_id("anone").tooltip("anone").menu(&menu);
    let tray = match app.default_window_icon() {
        Some(icon) => tray.icon(icon.clone()),
        None => tray,
    };
    // Some Linux desktops have no tray. The mascot has the same menu.
    if let Err(error) = tray.build(app) {
        eprintln!("there is no tray: {error}");
    }
    app.manage(Items { menu, recall, dismiss, put_away });
    Ok(())
}

pub fn show(window: &WebviewWindow) -> tauri::Result<()> {
    window.popup_menu(&window.state::<Items>().menu)
}

pub fn update(app: &AppHandle, view: &View) {
    let active = |is_mine: bool| {
        view.state.as_ref().is_some_and(|state| {
            let mut visits = state.visits.iter().filter(|v| v.state == VisitState::Active);
            visits.any(|v| (v.owner_id == state.me.user_id) == is_mine)
        })
    };
    let items = app.state::<Items>();
    let _ = items.recall.set_enabled(active(true));
    let _ = items.dismiss.set_enabled(active(false));
}
