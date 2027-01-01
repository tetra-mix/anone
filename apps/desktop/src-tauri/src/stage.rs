//! Connects the window with the mascots to the rest of the app. The window is on the main thread; everything else tells it
//! what to show from wherever it is.

use anone_core::{
    Actor, Place, Says, Scene,
    types::{Deed, Errand},
};
use anone_head::Person;
use anone_stage::{
    Event, Frame, Heard, Heed, Look as LookAt, Moment, Options, Roams, Size, Stage, Target, Wishes, Without,
};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, atomic::Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::{
    sync::{Notify, mpsc, oneshot},
    time::sleep,
};
use uuid::Uuid;

use crate::{App, chatter, log, menu, watch, windows};

thread_local! {
    /// Only on the main thread.
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
}

#[derive(Default)]
pub struct Shared {
    scene: Mutex<Scene>,
    wishes: Mutex<Wishes>,
    /// What the person said to everyone here, as far as the mascots get to know it.
    heard: Mutex<Vec<Heard>>,
    indoors: Mutex<Indoors>,
    /// What the head on this PC lets the mascots say to each other, and what it would like its own body to do.
    says: Mutex<HashMap<Uuid, Says>>,
    errand: Mutex<Option<Errand>>,
    comes_from: Mutex<Option<(f64, f64)>>,
    changed: Notify,
    around: Mutex<Option<Around>>,
    moment: Mutex<Option<Moment>>,
}

/// Whoever is here is in the window of the home as long as that is open, and not on the desktop.
#[derive(Default)]
struct Indoors {
    is_in: bool,
    /// The window goes once they are on the desktop again.
    closes: bool,
    /// Where they come down from then.
    feet: Option<(f64, f64)>,
    /// What had been said when they came in or went out. Nobody says it once more there.
    said: Vec<Uuid>,
    /// Who is in there, as the page knows it.
    actors: Vec<Actor>,
}

/// Where the window is, for what opens next to it.
#[derive(Clone, Copy)]
pub struct Around {
    pub window: Frame,
    /// What is free on the same screen.
    pub area: Frame,
    /// How much of a [`Frame`] a logical pixel of the system is.
    pub units: f64,
}

/// Hands scenes to the window, which shows them a moment later. The margin of a lease covers that.
pub struct WindowStage {
    app: AppHandle,
}

impl WindowStage {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl anone_core::Stage for WindowStage {
    fn show(&mut self, scene: &Scene) {
        let shared = self.app.state::<Shared>();
        *shared.scene.lock().unwrap() = scene.clone();
        shared.changed.notify_one();
        menu::name_mascots(&self.app, scene);
        // Who comes to visit is not to see what the person does.
        if has_guest(&self.app) {
            watch::interrupt(&self.app);
        }
    }
}

/// The next mascot comes down from there, which counts as a [`Frame`] does, and not from where the window was the last time.
pub fn comes_from(app: &AppHandle, feet: (f64, f64)) {
    *app.state::<Shared>().comes_from.lock().unwrap() = Some(feet);
}

/// The own mascot says something to its person once it has landed.
pub fn greet(app: &AppHandle, mascot: Uuid, text: String) {
    const LANDS: Duration = Duration::from_millis(1700);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        sleep(LANDS).await;
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64);
        set_says(&app, mascot, Says { turn: Uuid::new_v4(), text, done: true, at, aside: false });
    });
}

/// Puts the mascots out of sight, or back. They stay where they are, and visits go on.
pub fn put_away(app: &AppHandle, away: bool) {
    let shared = app.state::<Shared>();
    shared.wishes.lock().unwrap().put_away = away;
    shared.changed.notify_one();
}

/// Whether a magnifier says from now on that it looks at a window.
pub fn set_lens_tells(app: &AppHandle, tells: bool) {
    app.state::<Shared>().wishes.lock().unwrap().lens_tells = tells;
}

/// What the own mascot has come by to play with.
pub fn set_without(app: &AppHandle, without: Without) {
    app.state::<Shared>().wishes.lock().unwrap().without = without;
}

/// The own mascot is to go to a window and to show that it is about to look at it. None ends that.
pub fn look_at(app: &AppHandle, look: Option<LookAt>) {
    let shared = app.state::<Shared>();
    shared.wishes.lock().unwrap().look = look;
    shared.changed.notify_one();
}

pub fn has_guest(app: &AppHandle) -> bool {
    app.state::<Shared>().scene.lock().unwrap().actors.iter().any(|actor| actor.place == Place::Guest)
}

/// Whether the own mascot is here, and not out of sight.
pub fn is_seen(app: &AppHandle) -> bool {
    let shared = app.state::<Shared>();
    let is_away = shared.wishes.lock().unwrap().put_away || is_indoors(app);
    !is_away && shared.scene.lock().unwrap().actors.iter().any(|actor| actor.place == Place::Own)
}

/// Shows what has changed elsewhere.
pub fn refresh(app: &AppHandle) {
    app.state::<Shared>().changed.notify_one();
}

/// Whether the person is not to be disturbed right now: they have asked for that, something fills the screen, or they are in a call.
pub fn is_quiet(app: &AppHandle) -> bool {
    let moment = *app.state::<Shared>().moment.lock().unwrap();
    chatter::quiet(app).is_some() || moment.is_some_and(|moment| moment.is_quiet)
}

/// What the head may know of the person, to find a moment to talk. None: nobody can tell.
pub fn person(app: &AppHandle) -> Option<Person> {
    let moment = (*app.state::<Shared>().moment.lock().unwrap())?;
    Some(Person {
        idle: moment.idle,
        is_busy: moment.is_busy,
        is_quiet: is_quiet(app),
        sees: moment.is_seen && is_seen(app),
        is_writing: app.state::<Shared>().wishes.lock().unwrap().writing,
        sleeps: moment.sleeps,
    })
}

/// Something that the own mascot says to the person of its own accord.
pub fn says(app: &AppHandle, text: String) {
    let Some(mascot) = mascot_at(app, Place::Own) else { return };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    set_says(app, mascot, Says { turn: Uuid::new_v4(), text, done: true, at: now.as_millis() as i64, aside: false });
}

/// The cushion tells for a moment where the own mascot is.
pub fn ask_where(app: &AppHandle) {
    let shared = app.state::<Shared>();
    shared.wishes.lock().unwrap().asked = Some(Instant::now());
    shared.changed.notify_one();
}

/// The person turns to a mascot, or with None to something else.
pub fn heed(app: &AppHandle, mascot: Option<Uuid>) {
    let shared = app.state::<Shared>();
    shared.wishes.lock().unwrap().heed = mascot.map(|mascot| Heed { mascot, at: Instant::now() });
    shared.changed.notify_one();
}

/// The person writes something that is for everyone here.
pub fn write_to_all(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let mut wishes = shared.wishes.lock().unwrap();
    wishes.heed = None;
    wishes.typed = Some(Instant::now());
    shared.changed.notify_one();
}

/// All that the mascots get to know of a text.
fn gist(text: &str, scene: &Scene) -> Heard {
    let mut named = scene.actors.iter().filter(|actor| text.contains(&actor.name)).map(|actor| actor.place);
    Heard {
        // Who calls both means neither more than the other.
        named: named.next().filter(|_| named.next().is_none()),
        is_question: text.trim_end().ends_with(['?', '？']),
    }
}

/// The person says something to everyone here. It goes no further than this: the words are not kept, and not sent. Says
/// whether there is someone to hear it.
pub fn say_to_all(app: &AppHandle, text: &str) -> bool {
    let shared = app.state::<Shared>();
    let scene = shared.scene.lock().unwrap();
    if !cfg!(feature = "ambit") || scene.actors.len() < 2 {
        return false;
    }
    shared.heard.lock().unwrap().push(gist(text, &scene));
    shared.wishes.lock().unwrap().typed = None;
    shared.changed.notify_one();
    true
}

/// The bubble that the person writes in is open.
pub fn set_writing(app: &AppHandle, writing: bool) {
    let shared = app.state::<Shared>();
    shared.wishes.lock().unwrap().writing = writing;
    shared.changed.notify_one();
}

/// Something that a mascot says to the other one.
pub fn set_says(app: &AppHandle, mascot: Uuid, says: Says) {
    let shared = app.state::<Shared>();
    shared.says.lock().unwrap().insert(mascot, says);
    shared.changed.notify_one();
}

pub fn set_errand(app: &AppHandle, errand: Option<Errand>) {
    let shared = app.state::<Shared>();
    *shared.errand.lock().unwrap() = errand;
    shared.changed.notify_one();
}

/// The server knows nothing of what a head on this PC makes of things.
fn add_head(shared: &Shared, scene: &mut Scene) {
    let mut all = shared.says.lock().unwrap();
    all.retain(|mascot, _| scene.actors.iter().any(|actor| actor.mascot_id == *mascot));
    for actor in &mut scene.actors {
        let says = all.get(&actor.mascot_id);
        if let Some(says) = says.filter(|says| actor.says.as_ref().is_none_or(|known| known.at < says.at)) {
            actor.says = Some(says.clone());
        }
        if actor.place == Place::Own {
            actor.errand = actor.errand.or(*shared.errand.lock().unwrap());
        }
    }
}

fn turns(scene: &Scene, shared: &Shared) -> Vec<Uuid> {
    let here = scene.actors.iter().filter_map(|actor| actor.says.as_ref());
    here.chain(shared.says.lock().unwrap().values()).map(|says| says.turn).collect()
}

/// They come into the window of the home.
pub fn come_in(app: &AppHandle) {
    let shared = app.state::<Shared>();
    {
        let scene = shared.scene.lock().unwrap();
        let mut indoors = shared.indoors.lock().unwrap();
        if indoors.is_in || indoors.closes {
            return;
        }
        *indoors = Indoors { is_in: true, said: turns(&scene, &shared), ..Indoors::default() };
    }
    // There it cannot be looking at a window.
    watch::interrupt(app);
    shared.changed.notify_one();
}

/// They go back to the desktop, and come down from `feet`, which counts as a [`Frame`] does. None: they are where they live.
/// `closes`: the window goes, but not before they are there. Says whether there is anything to wait for.
pub fn go_out(app: &AppHandle, feet: Option<(f64, f64)>, closes: bool) -> bool {
    let shared = app.state::<Shared>();
    let scene = shared.scene.lock().unwrap();
    let mut indoors = shared.indoors.lock().unwrap();
    if !indoors.is_in {
        return false;
    }
    let feet = feet.filter(|_| !indoors.actors.is_empty());
    *indoors = Indoors { closes, feet, said: turns(&scene, &shared), ..Indoors::default() };
    shared.changed.notify_one();
    true
}

pub fn is_indoors(app: &AppHandle) -> bool {
    app.state::<Shared>().indoors.lock().unwrap().is_in
}

/// Who is in the window of the home.
pub fn indoors(app: &AppHandle) -> Vec<Actor> {
    app.state::<Shared>().indoors.lock().unwrap().actors.clone()
}

/// The part of the window that must not be covered, in logical pixels of the system from its left, and the middle of one
/// mascot.
#[derive(Clone, Copy)]
pub struct Feet {
    pub left: f64,
    pub right: f64,
    pub center: f64,
}

pub fn feet(app: &AppHandle, mascot: Option<Uuid>) -> Feet {
    let shared = app.state::<Shared>();
    let scene = shared.scene.lock().unwrap();
    let size = size(app).get();
    let box_of = |place| {
        let (left, right) = anone_stage::box_of(place);
        (left * size, right * size)
    };
    let places = || scene.actors.iter().map(|actor| (actor, box_of(actor.place)));
    let (left, right) = places().fold((f64::MAX, f64::MIN), |(l, r), (_, (left, right))| (l.min(left), r.max(right)));
    let (own_left, own_right) = box_of(Place::Own);
    let found = places().find(|(actor, _)| Some(actor.mascot_id) == mascot).map(|(_, place)| place);
    let (from, to) = found.unwrap_or((own_left, own_right));
    Feet { left: left.min(own_left), right: right.max(own_right), center: (from + to) / 2.0 }
}

pub fn roams(app: &AppHandle) -> Roams {
    app.state::<Shared>().wishes.lock().unwrap().roams
}

pub fn set_roams(app: &AppHandle, roams: Roams) {
    let shared = app.state::<Shared>();
    shared.wishes.lock().unwrap().roams = roams;
    shared.changed.notify_one();
    save(app, |saved| saved.roams = roams);
}

/// How large the mascots are on this desktop.
pub fn size(app: &AppHandle) -> Size {
    app.state::<Shared>().wishes.lock().unwrap().size
}

/// It is saved once the window has that size, together with its place.
pub fn set_size(app: &AppHandle, size: Size) {
    let shared = app.state::<Shared>();
    shared.wishes.lock().unwrap().size = size;
    shared.changed.notify_one();
}

/// Who is at a place on this desktop right now.
pub fn mascot_at(app: &AppHandle, place: Place) -> Option<Uuid> {
    let shared = app.state::<Shared>();
    let scene = shared.scene.lock().unwrap();
    scene.actors.iter().find(|actor| actor.place == place).map(|actor| actor.mascot_id)
}

pub fn around(app: &AppHandle) -> Option<Around> {
    *app.state::<Shared>().around.lock().unwrap()
}

/// Call it on the main thread.
pub fn create(app: &AppHandle) -> Result<(), String> {
    let (tell, mut told) = mpsc::unbounded_channel();
    let saved = saved(app);
    {
        let shared = app.state::<Shared>();
        let mut wishes = shared.wishes.lock().unwrap();
        (wishes.roams, wishes.size) = (saved.roams, saved.size);
    }
    let options = Options { catalog: catalog(app), position: saved.place, size: saved.size };
    let stage = Stage::new(options, move |event| {
        let _ = tell.send(event);
    })?;
    STAGE.set(Some(stage));

    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = told.recv().await {
            on_event(&handle, event);
        }
    });
    tauri::async_runtime::spawn(draw(app.clone()));
    Ok(())
}

/// Lets go of the window and the GPU. Call it on the main thread before the app ends.
pub fn close() {
    STAGE.take();
}

fn on_event(app: &AppHandle, event: Event) {
    let result = match event {
        // Whatever else a click does, now it means to let that be.
        Event::Click(Target::Mascot(_)) if watch::poke(app) => Ok(()),
        Event::Click(Target::Mascot(mascot)) if app.state::<App>().engine().is_some() => {
            windows::open_bubble(app, mascot)
        }
        Event::Click(Target::Cushion) => {
            ask_where(app);
            Ok(())
        }
        Event::Click(Target::Mascot(_)) => Ok(()),
        Event::Menu(target) => {
            let mascot = match target {
                Target::Mascot(mascot) => Some(mascot),
                Target::Cushion => None,
            };
            windows::open_menu(app, mascot)
        }
        Event::Changed => {
            app.state::<Shared>().changed.notify_one();
            Ok(())
        }
    };
    if let Err(error) = result {
        log::note(&format!("{event:?} came to nothing: {error}"));
    }
}

/// Ticks whenever something has changed or the stage wants to go on, and never while there is nothing to see.
async fn draw(app: AppHandle) {
    loop {
        let (tell, told) = oneshot::channel();
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let _ = tell.send(tick(&handle));
        });
        // Nobody answers when the app is closing.
        let Ok(pause) = told.await else { return };
        let shared = app.state::<Shared>();
        match pause {
            Some(pause) => tokio::select! {
                () = sleep(pause) => {}
                () = shared.changed.notified() => {}
            },
            None => shared.changed.notified().await,
        }
    }
}

fn tick(app: &AppHandle) -> Option<Duration> {
    STAGE.with_borrow_mut(|stage| {
        let stage = stage.as_mut()?;
        let shared = app.state::<Shared>();
        let mut scene = shared.scene.lock().unwrap().clone();
        add_head(&shared, &mut scene);
        let has_changed = {
            let mut wishes = shared.wishes.lock().unwrap();
            let is_asked = chatter::quiet(app).is_some();
            std::mem::replace(&mut wishes.quiet, is_asked) != is_asked
        };
        if has_changed {
            // The time may be over.
            menu::check_quiet(app);
        }
        let wishes = *shared.wishes.lock().unwrap();
        if is_quiet(app) {
            // They go on with their talk, and nobody has to read it.
            scene.actors.iter_mut().for_each(|actor| drop(actor.says.take_if(|says| says.aside)));
        }
        let closes = keep_indoors(app, &shared, stage, &mut scene);
        for heard in shared.heard.lock().unwrap().drain(..) {
            stage.hear(heard);
        }
        if !scene.actors.is_empty()
            && let Some(feet) = shared.comes_from.lock().unwrap().take()
        {
            stage.comes_from(feet);
        }
        let pause = stage.tick(&scene, wishes);
        *shared.moment.lock().unwrap() = stage.moment();
        if !scene.actors.is_empty() {
            windows::close_setup(app);
        }
        if closes {
            windows::close_home(app);
        }
        if let Some(window) = stage.shows_look() {
            watch::arrived(app, window);
        }
        let (window, area, units) = stage.surroundings();
        let around = area.map(|area| Around { window, area, units });
        let before = std::mem::replace(&mut *shared.around.lock().unwrap(), around);
        if before.map(|around| around.window) != around.map(|around| around.window) {
            windows::place_bubble(app);
            windows::place_menu(app);
            windows::place_gift(app);
        }
        windows::hide_gift(app);
        if let Some(trouble) = stage.trouble() {
            log::note(&trouble);
        }
        let has_given_up = stage.has_given_up();
        if app.state::<App>().drawn_simply.swap(has_given_up, Ordering::Relaxed) != has_given_up {
            log::note(if has_given_up { "the mascots are simple drawings now" } else { "the mascots are drawn again" });
            let _ = app.emit("snapshot", app.state::<App>().snapshot(app));
        }
        let mut deeds = stage.deeds();
        let told = stage.told();
        let (moods, errands) = (stage.moods(), stage.errands_done());
        if let Some((size, place)) = stage.resized() {
            save(app, |saved| (saved.size, saved.place) = (size, Some(place)));
        }
        if let Some(position) = stage.moved() {
            save(app, |saved| saved.place = Some(position));
            deeds.extend(scene.actors.iter().map(|actor| (actor.mascot_id, Deed::Move)));
        }
        if !(deeds.is_empty() && told.is_empty() && moods.is_empty() && errands.is_empty())
            && let Some(engine) = app.state::<App>().engine()
        {
            app.state::<App>().with_head(|head, own| {
                deeds.iter().for_each(|(mascot, deed)| head.lived(*mascot, *deed));
                moods.iter().filter(|(mascot, _)| *mascot == own).for_each(|(_, mood)| head.feels(*mood));
                errands.iter().filter(|(mascot, _)| *mascot == own).for_each(|(_, done)| head.ran_errand(*done));
            });
            tauri::async_runtime::spawn(async move {
                for (mascot, deed) in deeds {
                    engine.lived(mascot, deed).await;
                }
                for (mascot, mood) in moods {
                    engine.feels(mascot, mood).await;
                }
                for (mascot, errand) in errands {
                    engine.ran_errand(mascot, errand).await;
                }
                for (visit, kind) in told {
                    engine.told(visit, kind).await;
                }
            });
        }
        pause
    })
}

/// Takes those who are in the window of the home off the desktop. Says whether that window is to go now.
fn keep_indoors(app: &AppHandle, shared: &Shared, stage: &mut Stage, scene: &mut Scene) -> bool {
    let mut indoors = shared.indoors.lock().unwrap();
    for actor in &mut scene.actors {
        actor.says.take_if(|says| indoors.said.contains(&says.turn));
    }
    if indoors.is_in {
        scene.tales.clear();
        let mut actors = std::mem::take(&mut scene.actors);
        // It does not run errands in there.
        actors.iter_mut().for_each(|actor| actor.errand = None);
        if indoors.actors != actors {
            indoors.actors.clone_from(&actors);
            let _ = app.emit("indoors", actors);
        }
    } else if let Some(feet) = indoors.feet.take()
        && !scene.actors.is_empty()
    {
        stage.comes_out(feet);
    }
    std::mem::take(&mut indoors.closes)
}

pub fn catalog(app: &AppHandle) -> PathBuf {
    #[cfg(feature = "ambit")]
    if cfg!(debug_assertions) {
        return ambit::DEV_CATALOG.into();
    }
    app.path().resource_dir().unwrap_or_default().join("3Dmodels/catalog.json")
}

/// What the window is like the next time.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    place: Option<(f64, f64)>,
    roams: Roams,
    size: Size,
}

/// A file of this profile that lasts from one run of the app to the next.
pub fn config_file(app: &AppHandle, name: &str) -> Option<PathBuf> {
    Some(app.path().app_config_dir().ok()?.join(format!("{name}-{}.json", profile(app))))
}

/// The profile as part of the name of a file. It comes from the environment, and must not lead out of the folder.
pub fn profile(app: &AppHandle) -> String {
    app.state::<App>().profile.chars().filter(|c| c.is_alphanumeric()).collect()
}

pub fn write_config(file: &Path, content: &impl Serialize) -> std::io::Result<()> {
    std::fs::create_dir_all(file.parent().expect("it is in the config folder"))?;
    // Whatever happens meanwhile, one of the two is there as a whole.
    let new = file.with_extension("new");
    std::fs::write(&new, serde_json::to_vec(content)?)?;
    std::fs::rename(new, file)
}

fn saved(app: &AppHandle) -> Saved {
    let read = || serde_json::from_slice(&std::fs::read(config_file(app, "stage")?).ok()?).ok();
    read().unwrap_or_default()
}

fn save(app: &AppHandle, change: impl FnOnce(&mut Saved)) {
    let Some(file) = config_file(app, "stage") else { return };
    let mut saved = saved(app);
    change(&mut saved);
    if let Err(error) = write_config(&file, &saved) {
        log::note(&format!("the place and the settings of the window were not saved: {error}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_core::Actor;

    #[test]
    fn only_a_name_and_a_question_are_taken_from_a_text() {
        let actor = |place, name: &str| Actor {
            mascot_id: Uuid::nil(),
            place,
            name: name.into(),
            look: None,
            nature: Default::default(),
            owner_name: None,
            leaves_at: None,
            bond: Default::default(),
            fondness: Default::default(),
            loose: false,
            thinking: false,
            asleep: false,
            mood: None,
            errand: None,
            says: None,
            cue: None,
        };
        let actors = vec![actor(Place::Own, "ポポ"), actor(Place::Guest, "ミモ")];
        let scene = Scene { actors, ..Scene::default() };
        let heard = |named, is_question| Heard { named, is_question };
        assert_eq!(gist("何の話？", &scene), heard(None, true));
        assert_eq!(gist("ミモ、おいで", &scene), heard(Some(Place::Guest), false));
        assert_eq!(gist("ポポとミモは元気? ", &scene), heard(None, true));
    }
}
