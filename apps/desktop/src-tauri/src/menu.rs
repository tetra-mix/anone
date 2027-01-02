use anone_core::{Place, Scene, View, types::VisitState};
use anone_stage::Roams;
use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, Wry,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
};
use uuid::Uuid;

use crate::{App, chatter, chatter::Quiet, commands, log, quit, stage, unix_now, update as updates, watch, windows};

const HOME: &str = "家を開く";
const DIARY: &str = "日記を読む";
const NOBODY: &str = "いまは留守";
const NO_GUEST: &str = "お客さんはいない";
const CALL: &str = "そろそろ帰っておいで";
const DISMISS: &str = "お客さんを帰してあげる";
const REST: &str = "友達が来ないようにする（朝4時まで）";
const PUT_AWAY: &str = "画面から隠す";
const WATCH: &str = "アプリの画面を見る";
const ROAMS: &str = "動き";
const QUIET: &str = "話しかけない";
const HOW_LONG: [(&str, &str, Quiet); 2] =
    [("quiet_hour", "1時間", Quiet::Hour), ("quiet_today", "今日だけ", Quiet::Today)];
const MAY_TALK: &str = "もう話していいよ";
const HOW_OFTEN: [(&str, &str, Roams); 3] = [
    ("roams_never", "じっとしている", Roams::Never),
    ("roams_sometimes", "ときどき", Roams::Sometimes),
    ("roams_often", "よく動く", Roams::Often),
];
const NO_UPDATE: &str = concat!("anone ", env!("CARGO_PKG_VERSION"));
const QUIT: &str = "終了";

/// What changes in the menu of the tray. Everything that ends a visit is here too, for when no window opens.
struct Items {
    talk_to_own: MenuItem<Wry>,
    talk_to_guest: MenuItem<Wry>,
    call: MenuItem<Wry>,
    dismiss: MenuItem<Wry>,
    rest: CheckMenuItem<Wry>,
    put_away: CheckMenuItem<Wry>,
    watch: CheckMenuItem<Wry>,
    roams: Vec<CheckMenuItem<Wry>>,
    quiet: Vec<CheckMenuItem<Wry>>,
    may_talk: MenuItem<Wry>,
    update: MenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let home = MenuItem::with_id(app, "home", HOME, true, None::<&str>)?;
    let diary = MenuItem::with_id(app, "diary", DIARY, true, None::<&str>)?;
    // The mascots take clicks, but no keys and no screen reader. This does.
    let talk_to_own = MenuItem::with_id(app, "talk_to_own", NOBODY, false, None::<&str>)?;
    let talk_to_guest = MenuItem::with_id(app, "talk_to_guest", NO_GUEST, false, None::<&str>)?;
    let call = MenuItem::with_id(app, "call", CALL, false, None::<&str>)?;
    let dismiss = MenuItem::with_id(app, "dismiss", DISMISS, false, None::<&str>)?;
    let rest = CheckMenuItem::with_id(app, "rest", REST, false, false, None::<&str>)?;
    let put_away = CheckMenuItem::with_id(app, "put_away", PUT_AWAY, true, false, None::<&str>)?;
    let watch = CheckMenuItem::with_id(app, "watch", WATCH, true, false, None::<&str>)?;
    let roams = HOW_OFTEN
        .iter()
        .map(|(id, text, _)| CheckMenuItem::with_id(app, *id, text, true, false, None::<&str>))
        .collect::<tauri::Result<Vec<_>>>()?;
    let entries: Vec<_> = roams.iter().map(|item| item as &dyn tauri::menu::IsMenuItem<Wry>).collect();
    let how_often = Submenu::with_items(app, ROAMS, true, &entries)?;
    let quiet = HOW_LONG
        .iter()
        .map(|(id, text, _)| CheckMenuItem::with_id(app, *id, text, true, false, None::<&str>))
        .collect::<tauri::Result<Vec<_>>>()?;
    let may_talk = MenuItem::with_id(app, "may_talk", MAY_TALK, false, None::<&str>)?;
    let mut entries: Vec<_> = quiet.iter().map(|item| item as &dyn tauri::menu::IsMenuItem<Wry>).collect();
    entries.push(&may_talk);
    let be_quiet = Submenu::with_items(app, QUIET, true, &entries)?;
    let update = MenuItem::with_id(app, "update", NO_UPDATE, false, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", QUIT, true, None::<&str>)?;
    let line = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &home,
            &diary,
            &talk_to_own,
            &talk_to_guest,
            &call,
            &dismiss,
            &rest,
            &be_quiet,
            &how_often,
            &watch,
            &put_away,
            &line,
            &update,
            &quit_item,
        ],
    )?;

    app.on_menu_event(|app, event| choose(app, event.id().as_ref()));
    let tray = TrayIconBuilder::with_id("anone").tooltip("anone").menu(&menu);
    let tray = match app.default_window_icon() {
        Some(icon) => tray.icon(icon.clone()),
        None => tray,
    };
    // Some Linux desktops have no tray. The mascot has the same menu.
    if let Err(error) = tray.build(app) {
        log::note(&format!("there is no tray: {error}"));
    }
    app.manage(Items {
        talk_to_own,
        talk_to_guest,
        call,
        dismiss,
        rest,
        put_away,
        watch,
        roams,
        quiet,
        may_talk,
        update,
    });
    check_quiet(app);
    Ok(())
}

/// What is chosen in the tray, and in the menu beside a mascot.
pub fn choose(app: &AppHandle, id: &str) {
    match id {
        "home" => {
            let _ = windows::open_home(app);
        }
        "update" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                // The tray cannot say that it failed. The home can try again.
                if updates::install(&app).await.is_err() {
                    let _ = windows::open_home(&app);
                }
            });
        }
        "diary" => {
            let _ = windows::open_diary(app);
        }
        "talk_to_own" => talk(app, Place::Own),
        "talk_to_guest" => talk(app, Place::Guest),
        "call" => commands::end_visit(app, true),
        "dismiss" => commands::end_visit(app, false),
        "rest" => commands::set_rest(app, !rests_now(app)),
        "put_away" => {
            let away = app.state::<Items>().put_away.is_checked().unwrap_or(false);
            stage::put_away(app, away);
        }
        // From the menu of a mascot, which is out of sight then. The tray brings it back.
        "hide" => {
            let _ = app.state::<Items>().put_away.set_checked(true);
            stage::put_away(app, true);
        }
        "watch" => {
            watch::set_on(app, !watch::is_on(app));
            // To switch it on is of no use before something is allowed.
            if watch::is_on(app) {
                let _ = windows::open_home(app);
            }
        }
        "may_talk" => chatter::hush(app, None),
        "quit" => quit(app),
        id => {
            if let Some((_, _, roams)) = HOW_OFTEN.iter().find(|(known, _, _)| *known == id) {
                stage::set_roams(app, *roams);
                check_roams(app);
            }
            if let Some((_, _, quiet)) = HOW_LONG.iter().find(|(known, _, _)| *known == id) {
                chatter::hush(app, Some(*quiet));
            }
        }
    }
}

/// Whether no mascot comes today.
fn rests(view: &View) -> bool {
    view.state.as_ref().and_then(|state| state.me.rest_until).is_some_and(|until| unix_now() < until)
}

/// Do not hold on to what is seen of the engine when you call this.
fn rests_now(app: &AppHandle) -> bool {
    app.state::<App>().engine().is_some_and(|engine| rests(&engine.view().borrow()))
}

/// Checks the one that is chosen in the tray.
pub fn check_roams(app: &AppHandle) {
    let chosen = stage::roams(app);
    for (item, (_, _, roams)) in app.state::<Items>().roams.iter().zip(HOW_OFTEN) {
        let _ = item.set_checked(roams == chosen);
    }
    tell(app);
}

/// Checks for how long it is quiet in the tray, if it is.
pub fn check_quiet(app: &AppHandle) {
    let chosen = chatter::quiet(app).map(|(quiet, _)| quiet);
    let items = app.state::<Items>();
    for (item, (_, _, quiet)) in items.quiet.iter().zip(HOW_LONG) {
        let _ = item.set_checked(chosen == Some(quiet));
    }
    let _ = items.may_talk.set_enabled(chosen.is_some());
    tell(app);
}

pub fn check_watch(app: &AppHandle, on: bool) {
    let _ = app.state::<Items>().watch.set_checked(on);
    tell(app);
}

/// Lets the person change to a newer version from the tray.
pub fn tell_update(app: &AppHandle, version: &str) {
    let item = &app.state::<Items>().update;
    let _ = item.set_text(format!("v{version} に更新して開き直す"));
    let _ = item.set_enabled(true);
}

fn talk(app: &AppHandle, place: Place) {
    if let Some(mascot) = stage::mascot_at(app, place) {
        let _ = windows::open_bubble(app, mascot);
    }
}

/// What the menu beside a mascot cannot tell from the snapshot. See MenuView.tsx.
#[derive(Clone, Serialize)]
pub struct Shown {
    /// None: it is the menu of the cushion.
    mascot: Option<Uuid>,
    roams: Roams,
    /// None: there is no way to look at windows here.
    watches: Option<bool>,
    /// None: it may talk.
    quiet: Option<Quiet>,
}

pub fn shown(app: &AppHandle) -> Shown {
    Shown {
        mascot: *app.state::<App>().menu_of.lock().unwrap(),
        roams: stage::roams(app),
        watches: watch::is_possible(app).then(|| watch::is_on(app)),
        quiet: chatter::quiet(app).map(|(quiet, _)| quiet),
    }
}

/// Keeps the menu beside a mascot in step, if it is open.
pub fn tell(app: &AppHandle) {
    let _ = app.emit("menu", shown(app));
}

/// Keeps the tray in step with who is on the desktop.
pub fn name_mascots(app: &AppHandle, scene: &Scene) {
    let items = app.state::<Items>();
    for (item, place, nobody) in
        [(&items.talk_to_own, Place::Own, NOBODY), (&items.talk_to_guest, Place::Guest, NO_GUEST)]
    {
        let actor = scene.actors.iter().find(|actor| actor.place == place);
        let _ = item.set_text(actor.map_or(nobody.into(), |actor| format!("{}と話す", actor.name)));
        let _ = item.set_enabled(actor.is_some());
    }
}

pub fn update(app: &AppHandle, view: &View) {
    let active = |is_mine: bool| {
        view.state.as_ref().is_some_and(|state| {
            let mut visits = state.visits.iter().filter(|v| v.state == VisitState::Active);
            visits.any(|v| (v.owner_id == state.me.user_id) == is_mine)
        })
    };
    let items = app.state::<Items>();
    let _ = items.call.set_enabled(active(true));
    let _ = items.dismiss.set_enabled(active(false));
    let _ = items.rest.set_enabled(view.state.is_some());
    let _ = items.rest.set_checked(rests(view));
}
