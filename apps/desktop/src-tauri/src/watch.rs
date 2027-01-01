//! Looking at the windows that the person allows. `anone-sense` decides whether it may look, and when. Here is what it needs of the
//! app: eyes on a thread of their own, the body that goes there and shows it, and the diary that what it saw ends up in.

use anone_head::Looked;
use anone_mind::Kind;
use anone_sense::{
    App as Program, Eyes, Found, Judge, Observer, Permits, Reader, Refusal, Stage, Topics, WindowRef, Wits,
    can_be_allowed, system,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Mutex, MutexGuard, PoisonError,
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;

use crate::{App, diary, head, log, menu, stage, words};

/// How often to look at which window the person is, and while it is about to look at one.
const LOOKS: Duration = Duration::from_secs(1);
const WAITS: Duration = Duration::from_millis(100);
/// It was wished for, but nobody sees it, or it does not get there.
const GOES: Duration = Duration::from_secs(40);

pub struct Watch {
    permits: Permits,
    inner: Mutex<Inner>,
}

struct Inner {
    observer: Observer,
    /// What the apps that are allowed are called, by their ids.
    names: BTreeMap<String, String>,
    began: Option<Instant>,
    /// None where there is no way to look at windows.
    ask: Option<mpsc::Sender<oneshot::Sender<Vec<Program>>>>,
}

impl Default for Watch {
    fn default() -> Self {
        let permits = Permits::default();
        let observer = Observer::new(permits.clone()).hurried(head::haste());
        Self { permits, inner: Mutex::new(Inner { observer, names: BTreeMap::new(), began: None, ask: None }) }
    }
}

impl Watch {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether there is anything to do.
    fn is_wanted(&self) -> bool {
        self.permits.is_on() && !self.permits.apps().is_empty()
    }
}

/// As it is kept from one run to the next.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    on: bool,
    apps: BTreeMap<String, String>,
    /// Those of them in which it may also read what the person has typed.
    typed: BTreeSet<String>,
}

/// What the window shows.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    /// Whether windows can be looked at on this system at all.
    possible: bool,
    /// The system lets it read what is in windows. macOS wants the person to allow that.
    may_read: bool,
    /// The system lets it take pictures of windows. macOS wants the person to allow that, too.
    may_see: bool,
    on: bool,
    apps: Vec<Allowed>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Allowed {
    id: String,
    name: String,
    allowed: bool,
    /// It may also read what the person has typed there.
    typed: bool,
}

pub fn start(app: &AppHandle) {
    let watch = app.state::<Watch>();
    if let Some(saved) = saved(app) {
        let mut inner = watch.lock();
        for (id, name) in saved.apps {
            // One that an older version allowed may be among those that are never looked at by now.
            if watch.permits.allow(&Program { id: id.clone(), name: name.clone() }).is_ok() {
                watch.permits.set_typed(&id, saved.typed.contains(&id));
                inner.names.insert(id, name);
            }
        }
        watch.permits.set_on(saved.on);
    }
    let (ask, asked) = mpsc::channel();
    let handle = app.clone();
    let (tell, told) = mpsc::channel();
    let begun = thread::Builder::new().name("eyes".into()).spawn(move || {
        // On some systems they belong to the thread that made them.
        let eyes = eyes();
        let _ = tell.send(eyes.is_some());
        if let Some(mut eyes) = eyes {
            look_out(&handle, &mut *eyes, &asked);
        }
    });
    if begun.is_ok() && told.recv() == Ok(true) {
        watch.lock().ask = Some(ask);
    }
    shows(app);
}

fn eyes() -> Option<Box<dyn Eyes>> {
    #[cfg(all(target_os = "linux", debug_assertions))]
    return crate::try_eyes::open();
    #[cfg(not(all(target_os = "linux", debug_assertions)))]
    system::eyes()
}

fn may_read() -> bool {
    system::may_read() || cfg!(all(target_os = "linux", debug_assertions))
}

fn may_see() -> bool {
    system::may_see() || cfg!(all(target_os = "linux", debug_assertions))
}

fn look_out(app: &AppHandle, eyes: &mut dyn Eyes, asked: &mpsc::Receiver<oneshot::Sender<Vec<Program>>>) {
    let watch = app.state::<Watch>();
    loop {
        let is_idle = watch.lock().observer.stage() == Stage::Idle;
        match asked.recv_timeout(if is_idle { LOOKS } else { WAITS }) {
            Ok(answer) => {
                let _ = answer.send(eyes.windows().into_iter().map(|window| window.app).collect());
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        // Nobody looks at anything as long as nothing is allowed, not even at which window is where.
        if !watch.is_wanted() && is_idle {
            continue;
        }
        let front = eyes.windows().into_iter().next();
        let has_guest = stage::has_guest(app);
        let now = Instant::now();
        let (ended, job) = {
            let mut inner = watch.lock();
            let why = inner.observer.notice(front.as_ref(), has_guest, now);
            let is_late = inner.observer.stage() == Stage::Approach && inner.began.is_some_and(|at| now >= at + GOES);
            let ended = match why {
                Some(Refusal::NotAllowed) => Some(Looked::Stopped),
                Some(_) => Some(Looked::Interrupted),
                None => (is_late && inner.observer.stop()).then_some(Looked::Stopped),
            };
            (ended, inner.observer.job(now))
        };
        if let Some(how) = ended {
            over(app, how);
        }
        let Some(job) = job else { continue };
        // They go again right after this look. The judge takes its room with it, and the process that reads ends a while later.
        let mut reader = words::meanings(app).map(|(_, model)| Topics::new(model));
        let mut judge = words::judge(app);
        let wits = Wits {
            reader: reader.as_mut().map(|reader| reader as &mut dyn Reader),
            judge: judge.as_mut().map(|judge| judge as &mut dyn Judge),
        };
        let answer = job.run(eyes, wits);
        drop(judge);
        // None: the person has stopped it meanwhile, and has been told so.
        let Some(result) = watch.lock().observer.take(answer) else { continue };
        if let Err(why) = &result {
            log::note(&format!("it did not look at a window: {why}"));
        }
        let how = if result.is_ok() { Looked::Done } else { Looked::Stopped };
        let said = result.ok().flatten().and_then(|found| write_down(app, found));
        over(app, how);
        if let Some(fact) = said {
            // Otherwise it is in the diary all the same.
            if !stage::is_quiet(app) {
                stage::says(app, format!("{fact}。日記につけておくね"));
                app.state::<App>().with_head(|head, _| head.spoke());
            }
        }
    }
}

/// Into the diary, which decides who gets to hear of it. Says what is there now.
fn write_down(app: &AppHandle, found: Found) -> Option<String> {
    let owner = app.state::<App>().engine()?.view().borrow().state.as_ref().map(|state| state.me.name.clone())?;
    let at = unix_now();
    let fact = found.event(&owner, at)?.fact;
    // The same thing again on the same day is no news.
    let known = diary::with(app, |store| {
        let entries = store.entries()?;
        Ok(entries.iter().any(|e| e.event.kind == Kind::Seen && e.event.fact == fact && day(e.event.at) == day(at)))
    });
    if known.ok().flatten() == Some(true) {
        return None;
    }
    match diary::with(app, |store| found.remember(store, &owner, at)) {
        Ok(Some(Some(_))) => {
            diary::changed(app);
            Some(fact)
        }
        Ok(_) => None,
        Err(error) => {
            log::note(&format!("what it saw was not kept: {error}"));
            None
        }
    }
}

/// Takes the signs away, and lets the head go on with something else.
fn over(app: &AppHandle, how: Looked) {
    app.state::<Watch>().lock().began = None;
    stage::look_at(app, None);
    app.state::<App>().with_head(|head, _| head.observed(how));
}

/// Whether there is a window that it could look at now, with someone there to see that it does.
pub fn is_curious(app: &AppHandle) -> bool {
    // To say that it looks is to talk as well.
    may_read()
        && stage::is_seen(app)
        && !stage::is_quiet(app)
        && app.state::<Watch>().lock().observer.is_curious(Instant::now()).is_some()
}

/// Sets out to that window.
pub fn begin(app: &AppHandle) -> bool {
    let now = Instant::now();
    let watch = app.state::<Watch>();
    let window: Option<WindowRef> = {
        let mut inner = watch.lock();
        let window = inner.observer.is_curious(now).cloned();
        let window = window.filter(|window| inner.observer.begin(window, now).is_ok());
        inner.began = window.is_some().then_some(now);
        window
    };
    let Some(window) = window else { return false };
    let anone_sense::Frame { x, y, width, height } = window.frame;
    let frame = anone_stage::Frame { x, y, width, height };
    stage::look_at(app, Some(anone_stage::Look { window: window.id, frame }));
    true
}

/// The signs are there for everyone to see. Nothing is read for a while yet.
pub fn arrived(app: &AppHandle, window: u64) {
    let watch = app.state::<Watch>();
    let mut inner = watch.lock();
    if inner.observer.target().is_some_and(|target| target.id == window) {
        inner.observer.arrived(Instant::now());
    }
}

/// The person has poked it. False if it was not about to look at anything.
pub fn poke(app: &AppHandle) -> bool {
    let was_looking = app.state::<Watch>().lock().observer.stop();
    if was_looking {
        over(app, Looked::Stopped);
        stage::says(app, "わかった、見ないね".into());
    }
    was_looking
}

/// Someone has come to visit. It can look later.
pub fn interrupt(app: &AppHandle) {
    let was_looking = app.state::<Watch>().lock().observer.interrupt();
    if was_looking {
        over(app, Looked::Interrupted);
    }
}

/// It may not look any more, or nobody lives here.
pub fn drop_it(app: &AppHandle) {
    let was_looking = app.state::<Watch>().lock().observer.stop();
    if was_looking {
        over(app, Looked::Stopped);
    }
}

pub fn is_on(app: &AppHandle) -> bool {
    app.state::<Watch>().permits.is_on()
}

/// Whether there is a way to look at windows on this system.
pub fn is_possible(app: &AppHandle) -> bool {
    app.state::<Watch>().lock().ask.is_some()
}

pub fn set_on(app: &AppHandle, on: bool) {
    app.state::<Watch>().permits.set_on(on);
    if !on {
        drop_it(app);
    }
    changed(app);
}

/// The person allows an app, or takes that back.
pub fn allow(app: &AppHandle, program: Program, allowed: bool) -> Result<(), Refusal> {
    let watch = app.state::<Watch>();
    if allowed {
        watch.permits.allow(&program)?;
        watch.lock().names.insert(program.id, program.name);
        // Not before there is a reason for it.
        // While the mascot is made, a page of its own explains it first.
        if !may_read() && app.state::<App>().engine().is_some() {
            system::ask_to_read();
        }
    } else {
        watch.permits.take_back(&program.id);
        watch.lock().names.remove(&program.id);
        drop_it(app);
    }
    changed(app);
    Ok(())
}

/// Shows the person where to allow it.
pub fn ask_to_read() {
    // Only with that the app is in the list at all.
    system::ask_to_read();
    #[cfg(target_os = "macos")]
    let _ = tauri_plugin_opener::open_url(
        "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
        None::<&str>,
    );
}

/// The person lets it also read what they have typed in an app that they allow, or takes that back.
pub fn allow_typed(app: &AppHandle, id: &str, allowed: bool) {
    app.state::<Watch>().permits.set_typed(id, allowed);
    if !allowed {
        drop_it(app);
    }
    changed(app);
}

/// Whether it is on.
fn shows(app: &AppHandle) {
    menu::check_watch(app, is_on(app));
    stage::set_lens_tells(app, is_on(app));
}

fn changed(app: &AppHandle) {
    save(app);
    shows(app);
    tell(app);
}

/// Lets the window know how it is now.
pub fn tell(app: &AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let shown = shown(&handle).await;
        let _ = handle.emit("watching", shown);
    });
}

/// With the apps that have a window open now. Of those only the names are read.
pub async fn shown(app: &AppHandle) -> Shown {
    let watch = app.state::<Watch>();
    let (tell, told) = oneshot::channel();
    let possible = watch.lock().ask.as_ref().is_some_and(|ask| ask.send(tell).is_ok());
    let open = if possible { told.await.unwrap_or_default() } else { vec![] };
    let allowed = watch.lock().names.clone();
    let mut apps: BTreeMap<String, Allowed> = open
        .into_iter()
        .filter(can_be_allowed)
        .map(|Program { id, name }| {
            let typed = watch.permits.may_read_typed(&id);
            (id.clone(), Allowed { allowed: allowed.contains_key(&id), typed, id, name })
        })
        .collect();
    for (id, name) in allowed {
        let typed = watch.permits.may_read_typed(&id);
        apps.entry(id.clone()).or_insert(Allowed { id, name, allowed: true, typed });
    }
    let mut apps: Vec<_> = apps.into_values().collect();
    apps.sort_by(|a, b| b.allowed.cmp(&a.allowed).then_with(|| a.name.cmp(&b.name)));
    Shown { possible, may_read: may_read(), may_see: may_see(), on: watch.permits.is_on(), apps }
}

fn saved(app: &AppHandle) -> Option<Saved> {
    serde_json::from_slice(&std::fs::read(stage::config_file(app, "watch")?).ok()?).ok()
}

fn save(app: &AppHandle) {
    let Some(file) = stage::config_file(app, "watch") else { return };
    let watch = app.state::<Watch>();
    let apps = watch.lock().names.clone();
    let typed = apps.keys().filter(|id| watch.permits.may_read_typed(id)).cloned().collect();
    let saved = Saved { on: is_on(app), apps, typed };
    if let Err(error) = stage::write_config(&file, &saved) {
        log::note(&format!("which windows it may look at was not saved: {error}"));
    }
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64)
}

/// A number that changes at midnight, where the person is.
fn day(at: i64) -> i64 {
    use chrono::{Datelike, TimeZone};
    chrono::Local.timestamp_millis_opt(at).single().map_or(0, |time| time.num_days_from_ce().into())
}
