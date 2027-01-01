use crate::{
    chat::{Asked, Chat, Person, asks_for_quiet},
    chattiness::Chattiness,
    talk::{Next, Partner, Talk, feeling_of, for_owner, tastes_of, told_by_owner},
    visit,
};
use anone_core::{
    Engine, Error as Refused, Meeting, Says,
    types::{Deed, Errand, ErrandDone, ErrandEnd, ErrandKind, Mood, Pastime, State, Turn, TurnStatus, VisitState},
};
use anone_mind::{
    Draft, End, Error, Event, EventId, Feeling, Goal, GoalKind, Kind, Meaning, Peer, Refusal, Released, Situation,
    Source, Store, Who, candidates, choose, is_sensitive, meaning,
    model::{Model, Stop},
    resume,
    wire::Heard,
};
use anone_peer::{Side, Tell};
use anone_voice::{Before, Grounds, MOST_BEFORE, Manner, Open, Scene, Ways, open, reply, say, set_phrase};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{mpsc, oneshot},
    task::{AbortHandle, spawn_blocking},
    time::{MissedTickBehavior, interval, sleep},
};
use uuid::Uuid;

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;
/// An errand that the body has not found the time for is dropped after this long.
const ERRAND_MS: i64 = HOUR_MS / 2;
/// How long a line stays in mind so that it is not said again.
const MOST_LAST: usize = 8;
/// To find out what something means, also when the model has to start first. With the two seconds for the words it still has to fit
/// into a turn on a visit.
const UNDERSTANDS: Duration = Duration::from_millis(600);
/// How often it looks whether its person has a moment.
const TALKS: Duration = Duration::from_secs(2);
/// From the end of a visit until it has come in and looked round.
const GETS_HOME_MS: i64 = 20_000;
/// After a while it is another talk.
const IN_MIND_MS: i64 = HOUR_MS / 2;
const MOST_IN_MIND: usize = MOST_BEFORE;
/// By then this app knows of a visit that it has asked for.
const SETS_OUT_MS: i64 = 30_000;
const LONGEST_CUE: usize = 200;
/// What it reads of its memory before it answers, and in a quiet moment.
const MOST_READS: usize = 8;
const MOST_QUIET_READS: usize = 500;

/// What the head needs of the app around it.
pub trait Home: Send + Sync + 'static {
    /// Runs `action` on the memory of the mascot that lives here. None if there is none, or it cannot be read.
    fn memory<T>(&self, action: impl FnOnce(&mut Store) -> Result<T, Error>) -> Option<T>;
    /// Shows what a mascot that is here says to the other one.
    fn show(&self, mascot: Uuid, says: Says);
    /// What the body is to do next, if it can.
    fn errand(&self, errand: Option<Errand>);
    /// From 0 to 23, where the person is.
    fn hour(&self) -> u8;
    /// How its person wants it to talk.
    fn manner(&self) -> Manner;
    /// The diary has something new.
    fn changed(&self);
    /// How much it talks with its person by itself.
    fn chattiness(&self) -> Chattiness {
        Chattiness::default()
    }
    /// What its person is up to. None: nobody knows, and then it does not begin to talk.
    fn person(&self) -> Option<Person> {
        None
    }
    /// They have asked it to be quiet, or not to be any more.
    fn asked_for(&self, _: Asked) {}
    /// The name of the model that can tell what a text means, and the model. See [`anone_mind::meaning`].
    fn reader(&self) -> Option<(&'static str, Box<dyn Model>)> {
        None
    }
    /// Whether its model is good enough to find what to say to its person. See [`anone_voice::Offer::replies`].
    fn finds_replies(&self) -> bool {
        false
    }
    /// Whether it visits friends when it feels like it. Otherwise it only goes where its person sends it.
    fn goes_by_itself(&self) -> bool {
        true
    }
    /// Whether there is a window that it may look at, and could get curious about.
    fn can_observe(&self) -> bool {
        false
    }
    /// Sets out to look at that window. False if it cannot after all. What comes of it arrives by [`Head::observed`].
    fn observe(&self) -> bool {
        false
    }
}

/// Makes something that can speak. [`anone_mind::model::NoModel`] will do, and then it speaks in set phrases.
pub type Voice = Arc<dyn Fn() -> Box<dyn Model> + Send + Sync>;

/// How long things take. Tests are not as patient.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    /// From one thought about what to do to the next.
    pub thinks: Duration,
    /// How many times as fast the time goes by between two talks with its person.
    pub haste: u32,
    /// Someone has just arrived and is still looking round.
    pub settles: Duration,
    /// Between two talks of the same visit.
    pub pauses: Duration,
    pub stays: Duration,
    /// To read one line.
    pub reads: fn(&str) -> Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            thinks: Duration::from_secs(5 * 60),
            haste: 1,
            settles: Duration::from_secs(8),
            pauses: Duration::from_secs(4 * 60),
            stays: Duration::from_secs(12 * 60),
            reads: |text| Duration::from_millis(1400 + 110 * text.chars().count() as u64),
        }
    }
}

/// What has become of a look at a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Looked {
    Done,
    /// The person has stopped it, or it could not read anything.
    Stopped,
    /// Something came first, such as a guest.
    Interrupted,
}

enum Input {
    Said { mascot: Uuid, text: String },
    Deed(Uuid, Deed),
    Feels(Mood),
    Ran(ErrandDone),
    Busy(bool),
    Observed(Looked),
    Go(Uuid, oneshot::Sender<Result<(), Refused>>),
    Spoke,
    Hushed,
}

/// Dropping it ends all that it is doing.
pub struct Head {
    input: mpsc::UnboundedSender<Input>,
    task: AbortHandle,
}

impl Drop for Head {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Head {
    /// Must be called within a Tokio runtime. The engine has to be one with its own head.
    pub fn start(engine: Arc<Engine>, home: impl Home, voice: Voice, pace: Pace) -> Self {
        let (input, inputs) = mpsc::unbounded_channel();
        let all = Arc::new(All {
            engine,
            home,
            voice,
            pace,
            reads: Default::default(),
            asked: Mutex::default(),
            chat: Mutex::default(),
            before: Mutex::default(),
            began: unix_now(),
        });
        let task = tokio::spawn(run(all, inputs)).abort_handle();
        Self { input, task }
    }

    /// The person here says something to a mascot that is here. What they get to see of it comes with the view of the engine.
    pub fn hear(&self, mascot: Uuid, text: String) {
        let _ = self.input.send(Input::Said { mascot, text });
    }

    pub fn lived(&self, mascot: Uuid, deed: Deed) {
        let _ = self.input.send(Input::Deed(mascot, deed));
    }

    /// How the own mascot feels by now.
    pub fn feels(&self, mood: Mood) {
        let _ = self.input.send(Input::Feels(mood));
    }

    pub fn ran_errand(&self, errand: ErrandDone) {
        let _ = self.input.send(Input::Ran(errand));
    }

    /// It is over with the window that it had set out to.
    pub fn observed(&self, looked: Looked) {
        let _ = self.input.send(Input::Observed(looked));
    }

    /// Its person sends it to that friend, whatever it is doing. An error says why it stays.
    pub fn go(&self, friend: Uuid) -> oneshot::Receiver<Result<(), Refused>> {
        let (tell, told) = oneshot::channel();
        let _ = self.input.send(Input::Go(friend, tell));
        told
    }

    /// Its person has just got something to read from it that did not come from here.
    pub fn spoke(&self) {
        let _ = self.input.send(Input::Spoke);
    }

    /// Its person wants it to be quiet, and has said so in the menu.
    pub fn hushed(&self) {
        let _ = self.input.send(Input::Hushed);
    }

    /// The person has their hands on the keys, or not any more.
    pub fn is_busy(&self, busy: bool) {
        let _ = self.input.send(Input::Busy(busy));
    }
}

pub(crate) struct All<H> {
    pub engine: Arc<Engine>,
    pub home: H,
    voice: Voice,
    pub pace: Pace,
    /// Only one goes through the memory at a time.
    reads: tokio::sync::Mutex<()>,
    /// What the person here has asked a guest, whose head is elsewhere. By what the line calls it.
    pub asked: Mutex<HashMap<Uuid, Turn>>,
    chat: Mutex<Chat>,
    /// What it has just talked about with its person, and when. Only for as long as the app runs.
    before: Mutex<Vec<(i64, Before)>>,
    began: i64,
}

pub(crate) fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64)
}

impl<H: Home> All<H> {
    pub fn state(&self) -> Option<State> {
        self.engine.view().borrow().state.clone()
    }

    pub fn remember(&self, event: &Event, said: Option<&str>) {
        if self.home.memory(|store| store.remember(event, &event.fact, said)).is_some() {
            self.home.changed();
        }
    }

    /// What `text` means, if there is a model for that and it is quick enough.
    async fn meaning(&self, text: &str) -> Option<Meaning> {
        if text.trim().is_empty() {
            return None;
        }
        let until = Instant::now() + UNDERSTANDS;
        // What has just happened may be what it is about.
        self.reads(MOST_READS, UNDERSTANDS / 2).await;
        let (_, mut model) = self.home.reader()?;
        // What matters comes early, and a long text takes the model a lot of memory.
        let text: String = text.chars().take(LONGEST_CUE).collect();
        let rest = until.saturating_duration_since(Instant::now());
        spawn_blocking(move || meaning(&mut *model, &text, rest, &Stop::default()).ok()).await.ok()?
    }

    /// Goes through at most so much of the memory that it has not read yet. If it does not get far, it goes on the next time.
    async fn reads(&self, most: usize, within: Duration) {
        let Ok(_alone) = self.reads.try_lock() else { return };
        let Some((name, mut model)) = self.home.reader() else { return };
        let Some(unread) = self.home.memory(|store| store.unread(name, most)).filter(|all| !all.is_empty()) else {
            return;
        };
        let read = spawn_blocking(move || {
            let until = Instant::now() + within;
            let mut read: Vec<(EventId, String, Meaning)> = Vec::new();
            for (id, fact) in unread {
                let rest = until.saturating_duration_since(Instant::now());
                let Ok(meaning) = meaning(&mut *model, &fact, rest, &Stop::default()) else { break };
                read.push((id, fact, meaning));
            }
            read
        });
        let Ok(read) = read.await else { return };
        self.home
            .memory(|store| read.iter().try_for_each(|(id, fact, meaning)| store.has_read(*id, fact, name, meaning)));
    }

    pub fn partner(&self, meeting: &Meeting) -> Option<Partner> {
        let state = self.state()?;
        let friend = state.friends.iter().find(|friend| friend.mascot_id == meeting.mascot)?;
        Some(Partner { mascot: friend.mascot_id, mascot_name: friend.mascot_name.clone(), person: friend.user_id })
    }

    /// The same meeting, if it still goes on.
    pub fn meeting(&self, visit: Uuid) -> Option<Meeting> {
        self.engine.meetings().borrow().iter().find(|meeting| meeting.together.visit == visit).copied()
    }

    /// Thinks of something to say, and puts it in words that may go out. None: it has nothing to say, or may not.
    pub async fn line(&self, talk: &mut Talk, heard: Option<&str>, visit: Uuid) -> Option<Released> {
        // From before anything is looked up, so that whatever is taken back from now on counts.
        let now = unix_now();
        let cue = self.home.memory(|store| talk.cue(store, heard))?;
        let meaning = self.meaning(&cue).await;
        let (epoch, next) =
            self.home.memory(|store| Ok((store.epoch()?, talk.next(store, heard, meaning.as_ref(), now)?)))?;
        let next = next?;
        let (to, last, mut model) = (talk.with.mascot_name.clone(), talk.last.clone(), (self.voice)());
        let manner = self.home.manner();
        let (drafts, next) = spawn_blocking(move || {
            let scene = Scene { to: &to, is_owner: false, manner, last: &last, seed: now as u32 };
            let known = next.known(&to);
            let spoken = say(&next.say(), &scene, &mut *model, &Ways::default(), &Stop::default());
            let set = set_phrase(&next.say(), &scene);
            let first = spoken.into_draft(epoch, known.clone());
            // In case that the policy is stricter than the checks on the words.
            let atoms = if let Next::Tell(atom) = &next { vec![atom.clone()] } else { vec![] };
            ([first, Draft { text: set, atoms, known, epoch }], next)
        })
        .await
        .ok()?;
        drop(next);
        for draft in drafts {
            let text = draft.text.clone();
            let now = self.meeting(visit).map(|meeting| meeting.together);
            let is_friend = self
                .state()
                .zip(now)
                .is_some_and(|(state, now)| state.friends.iter().any(|friend| friend.user_id == now.friend));
            match self.home.memory(|store| Ok(store.release(draft, now, is_friend)))? {
                Ok(released) => {
                    talk.last.push(text);
                    let from = talk.last.len().saturating_sub(MOST_LAST);
                    talk.last.drain(..from);
                    return Some(released);
                }
                Err(Refusal::SaysMore) => {}
                Err(_) => return None,
            }
        }
        None
    }

    pub fn shows(&self, mascot: Uuid, text: &str) {
        let says = Says { turn: Uuid::new_v4(), text: text.into(), done: true, at: unix_now(), aside: true };
        self.home.show(mascot, says);
    }

    /// Its own person has said something to it at home.
    async fn answers(&self, mascot: Uuid, text: String) {
        let Some(state) = self.state() else { return };
        let mut turn = new_turn(mascot, &text);
        self.engine.show_turn(turn.clone()).await;
        let (now, owner) = (turn.at, state.me.name.clone());
        if let Some(asked) = asks_for_quiet(&text) {
            self.home.asked_for(asked);
            let what = if asked == Asked::Talk { Open::SpeaksAgain } else { Open::Hushes };
            match asked {
                Asked::Talk => self.notes(Chat::spoke),
                _ => drop(self.chats(|chat, store, now| chat.hushed(store, now))),
            }
            let scene = Scene { to: &owner, is_owner: true, manner: self.home.manner(), last: &[], seed: now as u32 };
            (turn.answer, turn.status) = (open(&what, &scene), TurnStatus::Done);
            return self.engine.show_turn(turn).await;
        }
        let asked = self.chats(|chat, store, now| chat.heard(store, &text, now)).flatten();
        let meaning = self.meaning(&text).await;
        let names: Vec<String> =
            state.friends.iter().flat_map(|friend| [friend.mascot_name.clone(), friend.name.clone()]).collect();
        let knows =
            self.home.memory(|store| for_owner(store, &text, &names, meaning.as_ref(), now)).unwrap_or_default();
        let mut model = (self.voice)();
        let (words, manner, may_find) = (text.clone(), self.home.manner(), self.home.finds_replies());
        let (before, own, hour) = (self.before(now), state.me.mascot_name.clone(), self.home.hour());
        let said = spawn_blocking(move || {
            let scene = Scene { to: &owner, is_owner: true, manner, last: &[], seed: now as u32 };
            let feeling = feeling_of(&words);
            let grounds = Grounds {
                may_find,
                own: &own,
                words: &words,
                knows: &knows,
                feeling,
                before: &before,
                names: &names,
                hour,
            };
            reply(&grounds, &scene, &mut *model, &Stop::default()).text
        });
        match said.await {
            Ok(answer) => (turn.answer, turn.status) = (answer, TurnStatus::Done),
            Err(_) => turn.status = TurnStatus::Failed,
        }
        if turn.status == TurnStatus::Done {
            self.keeps_in_mind(Before { words: text.clone(), answer: turn.answer.clone() });
        }
        let reads = (self.pace.reads)(&turn.answer).as_millis() as i64 * i64::from(self.pace.haste);
        self.engine.show_turn(turn).await;
        self.chats(|chat, store, now| chat.answered(store, mascot, &text, asked, now + reads));
        if let Some(event) = told_by_owner(&state.me.name, &text, asked, now).filter(|_| !is_sensitive(&text)) {
            self.remember(&event, Some(&text));
        }
    }

    /// What they have just talked about, unless that was a while ago.
    fn before(&self, now: i64) -> Vec<Before> {
        let mut before = self.before.lock().unwrap();
        // While they go on talking, how it began counts as well.
        if before.last().is_none_or(|(at, _)| now - at >= IN_MIND_MS) {
            before.clear();
        }
        before.iter().map(|(_, one)| one.clone()).collect()
    }

    fn keeps_in_mind(&self, one: Before) {
        let mut before = self.before.lock().unwrap();
        before.push((unix_now(), one));
        let too_many = before.len().saturating_sub(MOST_IN_MIND);
        before.drain(..too_many);
    }

    fn chats<T>(&self, action: impl FnOnce(&mut Chat, &mut Store, i64) -> Result<T, Error>) -> Option<T> {
        let mut chat = self.chat.lock().unwrap();
        self.home.memory(|store| action(&mut chat, store, self.hurried()))
    }

    /// The same for what needs no memory.
    fn notes(&self, action: impl FnOnce(&mut Chat, i64)) {
        action(&mut self.chat.lock().unwrap(), self.hurried());
    }

    /// The time by which it talks with its person.
    fn hurried(&self) -> i64 {
        self.began + (unix_now() - self.began) * i64::from(self.pace.haste)
    }

    /// Begins to talk with its person, if it has something to say and they have a moment.
    fn begins(&self, can_talk: bool) {
        let Some((state, mut person)) = self.state().zip(self.home.person()) else { return };
        person.sees &= can_talk;
        let (chattiness, hour) = (self.home.chattiness(), self.home.hour());
        let mascot = state.me.mascot_id;
        let line = self.chats(|chat, store, now| chat.next(store, mascot, person, chattiness, (now, hour)));
        let Some(line) = line.flatten() else { return };
        let scene = Scene {
            to: &state.me.name,
            is_owner: true,
            manner: self.home.manner(),
            last: &[],
            seed: unix_now() as u32,
        };
        let text = open(&line.open, &scene);
        self.keeps_in_mind(Before { words: String::new(), answer: text.clone() });
        self.home.show(mascot, Says { turn: Uuid::new_v4(), text, done: true, at: unix_now(), aside: false });
    }

    /// The person here says something to a guest. It goes to the PC where its head is, and nowhere else.
    async fn asks_guest(&self, mascot: Uuid, text: String) {
        let mut turn = new_turn(mascot, &text);
        self.engine.show_turn(turn.clone()).await;
        let meetings = self.engine.meetings();
        let visit = meetings.borrow().iter().find(|m| m.mascot == mascot).map(|m| m.together.visit);
        let told = match visit {
            Some(visit) => self.engine.tell(visit, Tell::Person(Heard(text))).await.ok(),
            None => None,
        };
        match told {
            Some(id) => drop(self.asked.lock().unwrap().insert(id, turn)),
            None => {
                turn.status = TurnStatus::Failed;
                self.engine.show_turn(turn).await;
            }
        }
    }
}

fn new_turn(mascot: Uuid, text: &str) -> Turn {
    Turn {
        id: Uuid::new_v4(),
        mascot_id: mascot,
        prompt: text.into(),
        answer: String::new(),
        status: TurnStatus::Pending,
        at: unix_now(),
        secret: false,
    }
}

struct Doing {
    /// In the memory.
    goal: i64,
    kind: GoalKind,
    peer: Option<Uuid>,
    /// None for a visit and for a look at a window, which are no errands of the body here.
    errand: Option<Uuid>,
    /// Where it is going, and since when.
    visit: Option<(Uuid, i64)>,
    until: i64,
}

/// What it has in mind, and how that went lately. Only for as long as the app runs.
#[derive(Default)]
struct Wants {
    mood: Option<Mood>,
    is_busy: bool,
    doing: Option<Doing>,
    /// By friend: how often in a row it came to nothing, and when it last did.
    refused: HashMap<Uuid, (u8, i64)>,
    done: Vec<(Uuid, GoalKind, i64)>,
}

async fn run<H: Home>(all: Arc<All<H>>, mut inputs: mpsc::UnboundedReceiver<Input>) {
    let mut meetings = all.engine.meetings();
    let mut visits = visit::Visits::default();
    let mut wants = Wants::default();
    let mut thinks = interval(all.pace.thinks);
    thinks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // It has just woken up.
    thinks.reset();
    let mut talks = interval(TALKS);
    talks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    talks.reset();
    let mut is_out = None;
    settle_in(&all).await;
    visits.keep(&all, &meetings.borrow_and_update().clone());
    loop {
        tokio::select! {
            changed = meetings.changed() => {
                if changed.is_err() {
                    return;
                }
                let now = meetings.borrow_and_update().clone();
                if let Some(doing) = wants.doing.take_if(|doing| doing.kind == GoalKind::Visit) {
                    let is_out = now.iter().any(|m| m.side == Side::Head);
                    if is_out { end(&all, &mut wants, doing, End::Done) } else { wants.doing = Some(doing) }
                }
                visits.keep(&all, &now);
                let before = std::mem::replace(
                    &mut is_out,
                    now.iter().find(|m| m.side == Side::Head).map(|m| m.together.visit),
                );
                if let Some(visit) = before.filter(|_| is_out.is_none()) {
                    all.notes(|chat, now| chat.came_home(visit, now + GETS_HOME_MS));
                }
            }
            input = inputs.recv() => match input {
                None => return,
                Some(Input::Said { mascot, text }) => {
                    let is_own = all.state().is_some_and(|state| state.me.mascot_id == mascot);
                    let all = all.clone();
                    // It goes on with everything else meanwhile.
                    tokio::spawn(async move {
                        if is_own { all.answers(mascot, text).await } else { all.asks_guest(mascot, text).await }
                    });
                }
                Some(Input::Deed(mascot, deed)) => {
                    if all.state().is_some_and(|state| state.me.mascot_id == mascot) {
                        if deed == Deed::Stroke {
                            all.chats(|chat, store, now| chat.stroked(store, now));
                        }
                        lives(&all, deed);
                    }
                    visits.lived(&all, mascot, deed).await;
                }
                Some(Input::Spoke) => all.notes(Chat::spoke),
                Some(Input::Hushed) => drop(all.chats(|chat, store, now| chat.hushed(store, now))),
                Some(Input::Feels(mood)) => wants.mood = Some(mood),
                Some(Input::Busy(busy)) => wants.is_busy = busy,
                Some(Input::Go(friend, tell)) => {
                    let went = all.engine.set_out(friend).await.map(drop);
                    if went.is_ok() && let Some(doing) = wants.doing.take() {
                        end(&all, &mut wants, doing, End::Cancelled);
                        all.home.errand(None);
                    }
                    let _ = tell.send(went);
                }
                Some(Input::Observed(looked)) => {
                    if let Some(doing) = wants.doing.take_if(|doing| doing.kind == GoalKind::Observe) {
                        match looked {
                            Looked::Done => end(&all, &mut wants, doing, End::Done),
                            Looked::Stopped => end(&all, &mut wants, doing, End::Cancelled),
                            // It stays in mind, for `think` to take it up again.
                            Looked::Interrupted => {}
                        }
                    }
                }
                Some(Input::Ran(ErrandDone { id, how })) => {
                    if let Some(doing) = wants.doing.take_if(|doing| doing.errand == Some(id)) {
                        let how = if how == ErrandEnd::Done { End::Done } else { End::Failed };
                        if (doing.kind, how) == (GoalKind::Explore, End::Done) {
                            all.notes(Chat::has_explored);
                        }
                        end(&all, &mut wants, doing, how);
                        all.home.errand(None);
                    }
                }
            },
            _ = talks.tick() => {
                // With a guest around, and while it looks at something, there is enough going on.
                let is_looking = wants.doing.as_ref().is_some_and(|doing| doing.kind == GoalKind::Observe);
                all.begins(!is_looking && meetings.borrow().is_empty());
            }
            _ = thinks.tick() => {
                if !wants.is_busy {
                    let all = all.clone();
                    tokio::spawn(async move { all.reads(MOST_QUIET_READS, Duration::from_secs(60)).await });
                }
                think(&all, &mut wants).await;
            }
        }
    }
}

/// What it knows from the beginning: what it likes, and who its friends are.
async fn settle_in<H: Home>(all: &All<H>) {
    let mut view = all.engine.view();
    while view.borrow_and_update().state.is_none() {
        if view.changed().await.is_err() {
            return;
        }
    }
    let Some(state) = all.state() else { return };
    let now = unix_now();
    all.home.memory(|store| {
        store.tidy(now)?;
        for worn in state.me.look.iter().flat_map(|look| look.accessories.values()) {
            store.keep_thing(&worn.asset)?;
        }
        if !store.entries()?.iter().any(|entry| entry.event.who == Who::Myself) {
            for event in tastes_of(state.me.mascot_id, now) {
                store.remember_open(&event, &event.fact)?;
            }
        }
        Ok(())
    });
    greet_friends(all, &state, now);
}

/// Whoever is new is worth a memory, which is also what makes it want to see them for the first time.
fn greet_friends<H: Home>(all: &All<H>, state: &State, now: i64) {
    let known = all.home.memory(|store| store.entries()).unwrap_or_default();
    for friend in &state.friends {
        if known.iter().any(|entry| entry.event.peer == Some(friend.mascot_id)) {
            continue;
        }
        let event = Event {
            at: now,
            kind: Kind::Talked,
            source: Source::Did,
            who: Who::Myself,
            fact: format!("{}と友達になった", friend.mascot_name),
            topics: vec!["友達".into(), friend.mascot_name.clone()],
            feeling: Feeling::Glad,
            peer: Some(friend.mascot_id),
            visit: None,
            from: vec![],
        };
        all.remember(&event, None);
    }
}

/// It earns something with what it does, and when it is at its computer it is in the shop. See things.rs of anone-mind. What its person
/// does with it earns nothing.
fn lives<H: Home>(all: &All<H>, deed: Deed) {
    let now = unix_now();
    match deed {
        Deed::Fun(Pastime::Computer) => drop(all.home.memory(|store| store.browses(now))),
        Deed::Fun(Pastime::Watch) => {}
        Deed::Fun(_) | Deed::Chat => drop(all.home.memory(|store| store.earns(1, now))),
        _ => {}
    }
}

fn end<H: Home>(all: &All<H>, wants: &mut Wants, doing: Doing, how: End) {
    let now = unix_now();
    all.home.memory(|store| store.end_goal(doing.goal, how, now));
    if (doing.kind, how) == (GoalKind::Explore, End::Done) && all.home.memory(|store| store.finds(now)) == Some(true) {
        all.home.changed();
    }
    let Some(peer) = doing.peer else { return };
    if how == End::Done {
        wants.refused.remove(&peer);
        wants.done.push((peer, doing.kind, now));
    } else if how == End::Failed {
        let refused = wants.refused.entry(peer).or_default();
        *refused = (refused.0.saturating_add(1), now);
    }
}

async fn think<H: Home>(all: &All<H>, wants: &mut Wants) {
    let now = unix_now();
    let Some(state) = all.state() else { return };
    greet_friends(all, &state, now);
    if let Some(doing) = wants.doing.take_if(|doing| now >= doing.until) {
        end(all, wants, doing, End::Expired);
        all.home.errand(None);
    }
    // It has not got there, and is at home again.
    let is_over = |(id, since): (Uuid, i64)| {
        let goes_on = state.visits.iter().any(|visit| visit.id == id && visit.state != VisitState::Closed);
        now - since >= SETS_OUT_MS && !goes_on
    };
    if let Some(doing) = wants.doing.take_if(|doing| doing.visit.is_some_and(is_over)) {
        end(all, wants, doing, End::Failed);
    }
    // One thing at a time, and while it is out the other PC has its body.
    let meetings = all.engine.meetings().borrow().clone();
    let is_out = meetings.iter().any(|meeting| meeting.side == Side::Head);
    if wants.doing.is_some() || is_out {
        return;
    }
    if all.home.memory(|store| store.unpacks(now)).flatten().is_some() {
        all.home.changed();
    }
    let Some(memories) = all.home.memory(|store| store.entries()) else { return };
    wants.done.retain(|(_, _, at)| now - at < DAY_MS);
    let peers = state.friends.iter().map(|friend| {
        let about = memories.iter().filter(|entry| entry.event.peer == Some(friend.mascot_id)).count();
        let (refused, refused_at) = wants.refused.get(&friend.mascot_id).copied().unwrap_or_default();
        let done = wants.done.iter().filter(|(peer, ..)| *peer == friend.mascot_id);
        let visited = memories
            .iter()
            .filter(|e| e.event.kind == Kind::Visited && e.event.peer == Some(friend.mascot_id))
            .map(|e| (GoalKind::Visit, e.event.at));
        Peer {
            mascot: friend.mascot_id,
            person: friend.user_id,
            closeness: (30 + 3 * about).min(90) as u8,
            // Only the server knows, and it does not say why not.
            is_open: true,
            is_here: meetings.iter().any(|meeting| meeting.mascot == friend.mascot_id),
            refused,
            refused_at,
            done: done.map(|(_, kind, at)| (*kind, *at)).chain(visited).collect(),
        }
    });
    let mood = wants.mood.unwrap_or(Mood { energy: 80, curiosity: 50, company: 50, space: 50 });
    let visits_today = memories.iter().filter(|e| e.event.kind == Kind::Visited && now - e.event.at < DAY_MS).count();
    let situation = Situation {
        now,
        hour: all.home.hour(),
        energy: mood.energy,
        // How much it would like to have to do with someone. Every talk takes some of that away.
        sociability: mood.company.min(100),
        // It has a feeling that there is something out there. So whoever has no friends yet gets something in the first days, too.
        curiosity: if all.home.memory(|store| store.could_find(now)) == Some(true) { 100 } else { mood.curiosity },
        is_busy: wants.is_busy,
        visits_today: visits_today as u32,
        can_observe: all.home.can_observe(),
        peers: peers.collect(),
        open: vec![],
    };
    let Some(waiting) = all.home.memory(|store| {
        store.expire_goals(now)?;
        store.goals(now)
    }) else {
        return;
    };
    let goes = all.home.goes_by_itself();
    let wishes = |situation: &Situation| {
        let mut wishes = candidates(situation, &memories);
        wishes.retain(|wish| goes || wish.kind != GoalKind::Visit);
        wishes
    };
    if let Some((id, goal)) = resume(&waiting, &wishes(&situation)) {
        return set_out(all, wants, &state, *id, goal).await;
    }
    let situation = Situation { open: waiting.into_iter().map(|(_, goal)| goal).collect(), ..situation };
    let options = wishes(&situation);
    let Some(wish) = choose(&options) else { return };
    if matches!(wish.kind, GoalKind::Rest | GoalKind::Idle) {
        // It makes up its mind about things while nothing else goes on.
        all.home.memory(|store| store.dream(now));
    }
    if wish.kind == GoalKind::Idle {
        return;
    }
    let goal = Goal {
        kind: wish.kind,
        peer: wish.peer,
        because: wish.because.clone(),
        not_before: now,
        expires_at: now + ERRAND_MS,
    };
    let Some(id) = all.home.memory(|store| store.plan_for(&goal)) else { return };
    set_out(all, wants, &state, id, &goal).await;
}

/// Does it, or for what was interrupted, starts over with it.
async fn set_out<H: Home>(all: &All<H>, wants: &mut Wants, state: &State, id: i64, goal: &Goal) {
    let errand = match goal.kind {
        GoalKind::Rest => Some(ErrandKind::Rest),
        GoalKind::Explore => Some(ErrandKind::Explore),
        GoalKind::Play => Some(ErrandKind::Play),
        GoalKind::Talk => Some(ErrandKind::Talk),
        GoalKind::Visit | GoalKind::Observe | GoalKind::Idle => None,
    };
    let errand = errand.map(|kind| Errand { id: Uuid::new_v4(), kind, with: goal.peer, for_ms: 0 });
    wants.doing = Some(Doing {
        goal: id,
        kind: goal.kind,
        peer: goal.peer,
        errand: errand.map(|errand| errand.id),
        visit: None,
        until: goal.expires_at,
    });
    if errand.is_some() {
        all.home.errand(errand);
        return;
    }
    if goal.kind == GoalKind::Observe {
        if !all.home.observe()
            && let Some(doing) = wants.doing.take()
        {
            end(all, wants, doing, End::Cancelled);
        }
        return;
    }
    let friend = state.friends.iter().find(|friend| Some(friend.mascot_id) == goal.peer);
    let Some(friend) = friend else { return };
    match all.engine.set_out(friend.user_id).await {
        Ok(visit) => {
            if let Some(doing) = &mut wants.doing {
                doing.visit = Some((visit.id, unix_now()));
            }
        }
        Err(why) => {
            if let Some(doing) = wants.doing.take() {
                // Being offline says nothing about the friend, and it can go as soon as that is over.
                if !matches!(why, Refused::Offline) {
                    end(all, wants, doing, End::Failed);
                }
            }
        }
    }
}

/// So that a line can be read.
pub(crate) async fn read(pace: &Pace, text: &str) {
    sleep((pace.reads)(text)).await;
}
