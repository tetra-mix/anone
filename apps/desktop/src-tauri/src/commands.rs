use anone_core::{Actor, Engine, Error, types::*};
use anone_head::Chattiness;
use anone_mind::{EventId, Store};
use anone_stage::Size;
use anone_voice::Manner;
use std::{sync::Arc, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, Wry, ipc::Invoke};
use tokio::time::sleep;
use uuid::Uuid;

use crate::{
    App, Snapshot, chatter, diary,
    diary::Diary,
    gift, log, manner, menu, newborn, outings, stage, update,
    wardrobe::{Found, Wardrobe},
    watch, windows, words,
};

/// From when it has moved in until it goes to see its first friend, if it is sent there.
const FIRST_OUTING: Duration = Duration::from_secs(20);

/// What the windows get when something fails: a code they have words for.
type Answer<T = ()> = Result<T, String>;

fn code(error: Error) -> String {
    match error {
        Error::Refused(code) => {
            serde_json::to_value(code).ok().and_then(|v| v.as_str().map(Into::into)).unwrap_or_default()
        }
        Error::Offline => "OFFLINE".into(),
        Error::Protocol => "PROTOCOL".into(),
    }
}

fn engine(app: &App) -> Answer<Arc<Engine>> {
    app.engine().ok_or_else(|| "UNAUTHORIZED".into())
}

/// Runs a call and then looks at what it changed.
async fn change<T>(app: &App, call: impl AsyncFnOnce(&anone_core::Api) -> Result<T, Error>) -> Answer<T> {
    let engine = engine(app)?;
    let result = call(engine.api()).await;
    engine.refresh().await;
    result.map_err(code)
}

pub fn handler() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        snapshot,
        read_again,
        open_history,
        open_diary,
        read_diary,
        is_sharing_explained,
        offers,
        get_offer,
        open_terms,
        stop_offer,
        remove_offer,
        manners,
        set_manner,
        has_explained_sharing,
        chattiness,
        set_chattiness,
        set_goes_by_itself,
        visit,
        ask_to_read,
        watching,
        set_watching,
        allow_app,
        allow_typed,
        cross_out,
        correct,
        forget,
        mascot_size,
        set_mascot_size,
        fit_bubble,
        gift,
        answer_gift,
        reach_for_gift,
        take_try,
        has_seen_thing,
        chat_with,
        close_window,
        menu,
        choose,
        dress_newborn,
        call_newborn,
        introduce,
        perform,
        move_in,
        join,
        sign_out,
        leave_server,
        extension,
        install_extension,
        open_privacy,
        update_state,
        look_for_update,
        install_update,
        put_off_update,
        open_release_notes,
        create_invite,
        redeem_invite,
        friends_online,
        set_receive,
        set_note,
        set_reply,
        keep_secret,
        rest,
        unfriend,
        wardrobe,
        indoors,
        come_in,
        talk_indoors,
        set_look,
        act,
        say,
        clear_turns,
        remember,
        draft,
        set_draft,
        say_to_all,
        set_draft_to_all,
    ]
}

/// Tells the own mascot to come home, which it does when it likes, or sends the guest home.
pub fn end_visit(handle: &AppHandle, mine: bool) {
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let app = handle.state::<App>();
        let Some(state) = app.engine().and_then(|e| e.view().borrow().state.clone()) else { return };
        let visit =
            state.visits.iter().find(|v| v.state == VisitState::Active && (v.owner_id == state.me.user_id) == mine);
        let action = if mine { VisitAction::Call } else { VisitAction::Dismiss };
        let Some(visit) = visit else { return };
        if change(&app, async |api| api.act(visit.mascot_id, visit.id, action).await).await.is_err() {
            // The home window shows where the mascot is, and can try again.
            let _ = windows::open_home(&handle);
        } else if mine {
            // What it says to that is on the cushion.
            stage::ask_where(&handle);
        }
    });
}

/// No mascot comes today, or they may again.
pub fn set_rest(handle: &AppHandle, on: bool) {
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let app = handle.state::<App>();
        if change(&app, async |api| api.rest(on).await).await.is_err() {
            // The check is as it was, and the home window can try again.
            if let Some(engine) = app.engine() {
                let now = engine.view().borrow().clone();
                menu::update(&handle, &now);
            }
            let _ = windows::open_home(&handle);
        }
    });
}

#[tauri::command]
fn snapshot(handle: AppHandle, app: State<App>) -> Snapshot {
    app.snapshot(&handle)
}

/// Asks the system once more who has signed in here.
#[tauri::command]
async fn read_again(handle: AppHandle, app: State<'_, App>) -> Answer {
    app.open(&handle).await;
    Ok(())
}

// Building a window in a command that is not async blocks for good on Windows.
#[tauri::command]
async fn open_history(handle: AppHandle) -> Answer {
    windows::open_history(&handle).map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_diary(handle: AppHandle) -> Answer {
    windows::open_diary(&handle).map_err(|e| e.to_string())
}

// What has to do with the diary is async as well: it waits for the disk, which the main thread must not.

/// None: nobody lives here yet.
#[tauri::command]
async fn read_diary(handle: AppHandle) -> Answer<Option<Diary>> {
    diary::with(&handle, |store| diary::read(store)).map_err(|error| diary::code(&error))
}

fn write(handle: &AppHandle, action: impl FnOnce(&mut Store) -> Result<(), anone_mind::Error>) -> Answer {
    let done = diary::with(handle, action).map_err(|error| diary::code(&error));
    diary::changed(handle);
    done?.ok_or_else(|| "UNAUTHORIZED".into())
}

/// The models that there are to get.
#[tauri::command]
async fn offers(handle: AppHandle) -> Vec<words::Shown> {
    words::offers(&handle)
}

#[tauri::command]
async fn get_offer(handle: AppHandle, id: String) -> Answer {
    if words::get(&handle, &id) { Ok(()) } else { Err("INVALID".into()) }
}

#[tauri::command]
async fn open_terms(id: String) -> Answer {
    if words::open_terms(&id) { Ok(()) } else { Err("INTERNAL".into()) }
}

#[tauri::command]
async fn stop_offer(handle: AppHandle) {
    words::stop(&handle);
}

#[tauri::command]
async fn remove_offer(handle: AppHandle, id: String) -> Answer {
    if words::remove(&handle, &id).await { Ok(()) } else { Err("INTERNAL".into()) }
}

/// The ways to talk that there are to choose from.
#[tauri::command]
async fn manners(handle: AppHandle) -> Vec<manner::Shown> {
    manner::all(&handle)
}

#[tauri::command]
async fn set_manner(handle: AppHandle, manner: Manner) -> Answer {
    if manner::choose(&handle, manner) { Ok(()) } else { Err("INTERNAL".into()) }
}

/// How much the own mascot talks by itself.
#[tauri::command]
async fn chattiness(handle: AppHandle) -> Chattiness {
    chatter::chattiness(&handle)
}

#[tauri::command]
async fn set_chattiness(handle: AppHandle, chattiness: Chattiness) -> Answer {
    if chatter::choose(&handle, chattiness) { Ok(()) } else { Err("INTERNAL".into()) }
}

/// Which windows it may look at.
#[tauri::command]
async fn watching(handle: AppHandle) -> watch::Shown {
    watch::shown(&handle).await
}

#[tauri::command]
async fn set_watching(handle: AppHandle, on: bool) {
    watch::set_on(&handle, on);
}

#[tauri::command]
async fn allow_app(handle: AppHandle, id: String, name: String, allowed: bool) -> Answer {
    watch::allow(&handle, anone_sense::App { id, name }, allowed).map_err(|_| "INVALID".into())
}

#[tauri::command]
async fn allow_typed(handle: AppHandle, id: String, allowed: bool) {
    watch::allow_typed(&handle, &id, allowed);
}

/// Whether the person has read that friends are told of what is in the diary. Nobody who lives here: nothing to explain.
#[tauri::command]
async fn is_sharing_explained(handle: AppHandle) -> Answer<bool> {
    let is_explained = diary::with(&handle, |store| store.is_explained()).map_err(|error| diary::code(&error))?;
    Ok(is_explained.unwrap_or(true))
}

#[tauri::command]
async fn has_explained_sharing(handle: AppHandle, app: State<'_, App>) -> Answer {
    if app.engine().is_none() {
        newborn::has_explained(&handle);
        return Ok(());
    }
    write(&handle, Store::has_explained)
}

/// Whether the own mascot visits friends when it feels like it.
#[tauri::command]
async fn set_goes_by_itself(handle: AppHandle, app: State<'_, App>, on: bool) -> Answer {
    outings::save(&handle, on)?;
    let _ = handle.emit("snapshot", app.snapshot(&handle));
    Ok(())
}

/// The person sends it to a friend. One that has not moved in yet goes after that.
#[tauri::command]
async fn visit(handle: AppHandle, app: State<'_, App>, friend: Uuid) -> Answer {
    if app.engine().is_none() {
        newborn::send_to(&handle, friend);
        return Ok(());
    }
    let went = app.with_head(|head, _| head.go(friend)).ok_or("UNAVAILABLE")?;
    went.await.map_err(|_| "INTERNAL")?.map_err(code)
}

/// Lets macOS ask for what it takes to read what is in windows, and opens the place where the person allows it.
#[tauri::command]
async fn ask_to_read() {
    watch::ask_to_read();
}

#[tauri::command]
async fn cross_out(handle: AppHandle, id: i64, on: bool) -> Answer {
    write(&handle, |store| store.block(EventId(id), on))
}

#[tauri::command]
async fn correct(handle: AppHandle, id: i64, fact: String) -> Answer {
    let fact = diary::corrected(&fact).ok_or("INVALID")?;
    write(&handle, |store| store.correct(EventId(id), &fact))
}

#[tauri::command]
async fn forget(handle: AppHandle, id: i64) -> Answer {
    write(&handle, |store| store.forget(EventId(id)))
}

/// How large the mascots are on the desktop, where 1 is as they were at first.
#[tauri::command]
fn mascot_size(handle: AppHandle) -> Size {
    stage::size(&handle)
}

#[tauri::command]
fn set_mascot_size(handle: AppHandle, size: Size) {
    stage::set_size(&handle, size);
}

#[tauri::command]
fn fit_bubble(window: WebviewWindow, height: f64) -> Answer {
    windows::fit_bubble(&window, height).map_err(|e| e.to_string())
}

/// What the mascot has come by, and its person has not been told of.
#[tauri::command]
async fn gift(handle: AppHandle) -> Option<gift::Gift> {
    gift::waiting(&handle)
}

#[tauri::command]
async fn answer_gift(handle: AppHandle, id: String, tries: bool) -> Answer {
    gift::answer(&handle, &id, tries).map_err(|error| diary::code(&error))
}

/// The person is about to press something in there, so the mascot had better not walk on with it.
#[tauri::command]
fn reach_for_gift(handle: AppHandle, app: State<App>) {
    stage::heed(&handle, app.mascot());
}

/// What the person would like to see on their mascot. It is only said once.
#[tauri::command]
fn take_try(app: State<App>) -> Option<String> {
    app.tries.lock().unwrap().take()
}

/// The person has looked at it in the wardrobe.
#[tauri::command]
async fn has_seen_thing(handle: AppHandle, id: String) -> Answer {
    write(&handle, |store| store.has_seen_thing(&id))
}

#[tauri::command]
fn chat_with(app: State<App>) -> Option<Uuid> {
    *app.chat_with.lock().unwrap()
}

/// What the menu beside a mascot shows.
#[tauri::command]
fn menu(handle: AppHandle) -> menu::Shown {
    menu::shown(&handle)
}

/// The person has chosen something in the menu beside a mascot.
#[tauri::command]
async fn choose(handle: AppHandle, id: String) {
    menu::choose(&handle, &id);
}

#[tauri::command]
fn close_window(window: WebviewWindow) -> Answer {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn dress_newborn(handle: AppHandle, look: Look) {
    newborn::dress(&handle, look);
}

/// A name that the server will take later.
fn name(name: &str) -> Answer<&str> {
    const LONGEST: usize = 24;
    let name = name.trim();
    if name.is_empty() || name.encode_utf16().count() > LONGEST { Err("INVALID".into()) } else { Ok(name) }
}

#[tauri::command]
fn call_newborn(handle: AppHandle, name: &str) -> Answer {
    newborn::call(&handle, self::name(name)?);
    Ok(())
}

/// The person says who they are.
#[tauri::command]
fn introduce(handle: AppHandle, name: &str) -> Answer {
    newborn::introduce(&handle, self::name(name)?);
    Ok(())
}

/// The mascot comes out of the window and lives on the desktop from now on.
#[tauri::command]
async fn move_in(handle: AppHandle, app: State<'_, App>) -> Answer {
    if app.engine().is_some() {
        return Err("CONFLICT".into());
    }
    let newborn = newborn::moves_in(&handle).ok_or("INVALID")?;
    windows::let_out(&handle).await;
    newborn::begin(&handle, &newborn).await;
    if newborn.is_explained() {
        let _ = write(&handle, Store::has_explained);
    }
    stage::greet(&handle, newborn.mascot(), format!("{}、よろしく", newborn.person()));
    if let Some(friend) = newborn.goes_to() {
        tauri::async_runtime::spawn(async move {
            // Its person is to see it here first.
            sleep(FIRST_OUTING).await;
            let went = handle.state::<App>().with_head(|head, _| head.go(friend));
            if let Some(went) = went
                && let Ok(Err(why)) = went.await
            {
                log::note(&format!("it did not go to see the friend: {why}"));
            }
        });
    }
    Ok(())
}

/// Makes friends with whoever gave the code. Whoever is not registered yet is so from then on.
#[tauri::command]
async fn join(handle: AppHandle, app: State<'_, App>, code: String) -> Answer {
    let code = code.trim();
    let joined = match app.engine() {
        None => newborn::befriend(&handle, code).await,
        Some(_) => newborn::join(&handle, Some(code)).await,
    };
    joined.map_err(self::code)
}

/// One picture of those who act in the window where a mascot is made. See theater.rs.
#[cfg(feature = "ambit")]
#[tauri::command]
fn perform(handle: AppHandle, play: crate::theater::Play) -> Answer<tauri::ipc::Response> {
    crate::theater::perform(&handle, play)
}

#[cfg(not(feature = "ambit"))]
#[tauri::command]
fn perform() -> Answer {
    Err("UNAVAILABLE".into())
}

#[tauri::command]
async fn sign_out(handle: AppHandle, app: State<'_, App>) -> Answer {
    app.sign_out(&handle).await;
    windows::open_home(&handle).map_err(|e| e.to_string())
}

/// The server forgets the person and their mascot, and both go on living here.
#[tauri::command]
async fn leave_server(handle: AppHandle) -> Answer {
    newborn::leave_server(&handle).await.map_err(code)
}

/// What GNOME needs, so that the mascots can go everywhere there. None on all other desktops, and where it is at work.
#[derive(serde::Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(not(target_os = "linux"), expect(dead_code))]
enum Extension {
    Missing,
    /// GNOME looks for new ones only when the person signs in.
    Waits,
}

#[tauri::command]
fn extension() -> Option<Extension> {
    #[cfg(target_os = "linux")]
    {
        use anone_stage::desktop::{is_installed, wants_extension};
        wants_extension().then(|| if is_installed() { Extension::Waits } else { Extension::Missing })
    }
    #[cfg(not(target_os = "linux"))]
    None
}

#[tauri::command]
fn install_extension() -> Answer<Option<Extension>> {
    #[cfg(target_os = "linux")]
    anone_stage::desktop::install().map_err(|error| {
        eprintln!("the extension could not be put into GNOME: {error}");
        "INTERNAL".to_string()
    })?;
    Ok(extension())
}

#[tauri::command]
async fn open_privacy() -> Answer {
    const PAGE: &str = "https://tetra-mix.github.io/anone/privacy/";
    tauri_plugin_opener::open_url(PAGE, None::<&str>).map_err(|_| "INTERNAL".into())
}

#[tauri::command]
fn update_state(handle: AppHandle) -> update::Shown {
    update::shown(&handle)
}

#[tauri::command]
async fn look_for_update(handle: AppHandle) -> Answer {
    update::look(&handle).await.map_err(Into::into)
}

/// The app ends with this, and the new one starts.
#[tauri::command]
async fn install_update(handle: AppHandle) -> Answer {
    update::install(&handle).await.map_err(Into::into)
}

#[tauri::command]
async fn put_off_update(handle: AppHandle) {
    update::put_off(&handle);
}

/// What is new in the version that there is to change to.
#[tauri::command]
async fn open_release_notes(handle: AppHandle) -> Answer {
    let page = update::notes(&handle).ok_or("CONFLICT")?;
    tauri_plugin_opener::open_url(page, None::<&str>).map_err(|_| "INTERNAL".into())
}

#[tauri::command]
async fn create_invite(handle: AppHandle, app: State<'_, App>) -> Answer<Invite> {
    if app.engine().is_none() {
        return newborn::invite(&handle).await.map_err(code);
    }
    // The server has to know who invites.
    if app.is_alone_here() {
        newborn::join(&handle, None).await.map_err(code)?;
    }
    change(&app, async |api| api.create_invite().await).await
}

#[tauri::command]
async fn redeem_invite(app: State<'_, App>, code: &str) -> Answer {
    change(&app, async |api| api.redeem_invite(code).await).await
}

/// Which friends have their app open right now.
#[tauri::command]
async fn friends_online(app: State<'_, App>) -> Answer<Vec<Uuid>> {
    engine(&app)?.api().friends_online().await.map_err(code)
}

#[tauri::command]
async fn set_receive(app: State<'_, App>, friend: Uuid, receive: Receive) -> Answer {
    change(&app, async |api| api.set_receive(friend, receive).await).await
}

#[tauri::command]
async fn set_note(app: State<'_, App>, friend: Uuid, note: Option<String>) -> Answer {
    change(&app, async |api| api.set_note(friend, note.as_deref()).await).await
}

#[tauri::command]
async fn set_reply(app: State<'_, App>, mascot: Uuid, visit: Uuid, note: &str) -> Answer {
    change(&app, async |api| api.set_reply(mascot, visit, note).await.map(drop)).await
}

#[tauri::command]
async fn keep_secret(app: State<'_, App>, turn: Uuid) -> Answer {
    change(&app, async |api| api.keep_secret(turn).await).await
}

#[tauri::command]
async fn rest(app: State<'_, App>, on: bool) -> Answer {
    change(&app, async |api| api.rest(on).await).await
}

#[tauri::command]
async fn unfriend(handle: AppHandle, app: State<'_, App>, friend: Uuid) -> Answer {
    let engine = engine(&app)?;
    let friends = engine.view().borrow().state.as_ref().map(|state| state.friends.clone()).unwrap_or_default();
    // Not by the API alone: the line to their PC is cut at once.
    engine.unfriend(friend).await.map_err(code)?;
    match friends.iter().find(|known| known.user_id == friend) {
        Some(known) => write(&handle, |store| store.forget_friend(known.mascot_id, friend)),
        None => Ok(()),
    }
}

/// None when the app draws its mascots without Ambit.
#[tauri::command]
async fn wardrobe(handle: AppHandle, app: State<'_, App>) -> Answer<Option<Wardrobe>> {
    // A mascot whose head is at the server has no memory here, and comes by nothing. Before one lives here, it is the first day.
    let has_memory = app.with_head(|_, _| ()).is_some() || app.engine().is_none();
    let things = || {
        let all = diary::with(&handle, |store| store.things()).ok().flatten().unwrap_or_default();
        all.into_iter().map(|(id, has)| (id, Found { from: has.from, is_new: has.is_new })).collect()
    };
    Ok(Wardrobe::read(&stage::catalog(&handle), has_memory.then(things).as_ref()).ok())
}

/// Who is in the window of the home.
#[tauri::command]
fn indoors(handle: AppHandle) -> Vec<Actor> {
    stage::indoors(&handle)
}

/// The window of the home is there to be seen, or the person has put it away for now.
#[tauri::command]
fn come_in(handle: AppHandle, window: WebviewWindow, seen: bool) {
    if seen {
        stage::come_in(&handle);
    } else if window.is_minimized().unwrap_or(false) {
        stage::go_out(&handle, None, false);
    }
}

/// The person turns to a mascot in the window of the home, with its feet there.
#[tauri::command]
async fn talk_indoors(handle: AppHandle, mascot: Uuid, feet: (f64, f64)) -> Answer {
    windows::talk_indoors(&handle, mascot, feet).map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_look(handle: AppHandle, app: State<'_, App>, mascot: Uuid, look: Look) -> Answer {
    if app.is_alone_here() {
        newborn::dress(&handle, look.clone());
    }
    change(&app, async |api| api.set_look(mascot, &look).await).await
}

#[tauri::command]
async fn act(app: State<'_, App>, mascot: Uuid, visit: Uuid, action: VisitAction) -> Answer {
    change(&app, async |api| api.act(mascot, visit, action).await).await.map(drop)
}

#[tauri::command]
async fn say(app: State<'_, App>, mascot: Uuid, text: String, sent_to: Option<String>) -> Answer {
    let engine = engine(&app)?;
    // A guest whose head is at its home gets it directly from here. For any other one the server answers.
    let is_linked = engine.meetings().borrow().iter().any(|meeting| meeting.mascot == mascot);
    let hears = app.with_head(|head, own| {
        let hears = mascot == own || is_linked;
        if hears {
            head.hear(mascot, text.clone());
        }
        hears
    });
    if hears == Some(true) {
        engine.lived(mascot, Deed::Talk).await;
        return Ok(());
    }
    engine.say(mascot, text, sent_to).await.map(drop).map_err(code)
}

#[tauri::command]
async fn remember(app: State<'_, App>, on: bool) -> Answer {
    change(&app, async |api| api.remember(on).await).await
}

#[tauri::command]
async fn clear_turns(app: State<'_, App>, mascot: Uuid) -> Answer {
    engine(&app)?.clear_turns(mascot).await.map_err(code)
}

#[tauri::command]
fn draft(app: State<App>, mascot: Uuid) -> String {
    app.drafts.lock().unwrap().get(&mascot).cloned().unwrap_or_default()
}

#[tauri::command]
fn set_draft(handle: AppHandle, app: State<App>, mascot: Uuid, text: String) {
    stage::heed(&handle, Some(mascot));
    app.drafts.lock().unwrap().insert(mascot, text);
}

#[tauri::command]
fn say_to_all(handle: AppHandle, text: String) -> Answer {
    if stage::say_to_all(&handle, &text) { Ok(()) } else { Err("NOBODY".into()) }
}

/// It belongs to the visit, so nobody else ever finds it.
#[tauri::command]
fn set_draft_to_all(handle: AppHandle, app: State<App>, visit: Uuid, text: String) {
    stage::write_to_all(&handle);
    app.drafts.lock().unwrap().insert(visit, text);
}
