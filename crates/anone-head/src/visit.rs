//! What a head does while two mascots are together. Whoever has both bodies says whose turn it is.

use crate::{
    head::{All, Home, read, unix_now},
    talk::{Partner, Talk},
};
use anone_core::{
    Heard, Meeting,
    types::{Bond, Deed, TurnStatus},
};
use anone_mind::{
    Event, Feeling, Kind, Source, Thing, Who,
    wire::{BodyDeed, Message, Why, Words},
};
use anone_peer::{ANSWER, Side, TURN, Tell};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::broadcast::{Receiver, error::RecvError},
    task::AbortHandle,
    time::{Instant, sleep, timeout},
};
use uuid::Uuid;

/// Both together, in one talk.
const MOST_LINES: usize = 6;
const MOST_TALKS: usize = 3;
/// The answer also has to get here.
const WAITS: Duration = TURN.saturating_add(Duration::from_millis(500));

/// How often it looks for questions that nobody answers any more.
const GIVES_UP: Duration = Duration::from_secs(2);

/// Hangs up when it is dropped.
struct Running(AbortHandle);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[derive(Default)]
pub struct Visits {
    running: HashMap<Uuid, (Meeting, Running)>,
    /// A visit that goes on after the line was gone for a moment is the same one.
    known: HashSet<Uuid>,
    /// By visit and mascot: that they get along again has come up.
    made_up: HashSet<(Uuid, Uuid)>,
}

impl Visits {
    pub fn keep<H: Home>(&mut self, all: &Arc<All<H>>, now: &[Meeting]) {
        self.running.retain(|visit, _| now.iter().any(|meeting| meeting.together.visit == *visit));
        for &meeting in now {
            let visit = meeting.together.visit;
            if self.running.contains_key(&visit) {
                continue;
            }
            let Some(partner) = all.partner(&meeting) else { continue };
            // The app may have been started again meanwhile.
            let is_new = self.known.insert(visit) && remember_once(all, &arrival(&meeting, &partner));
            let heard = all.engine.hears();
            let all = all.clone();
            let task = tokio::spawn(async move {
                match meeting.side {
                    Side::Head => guest(&all, meeting, partner, heard).await,
                    Side::Body => host(&all, meeting, partner, heard, is_new).await,
                }
            });
            self.running.insert(visit, (meeting, Running(task.abort_handle())));
        }
    }

    /// Something has happened to a mascot here.
    pub async fn lived<H: Home>(&mut self, all: &All<H>, mascot: Uuid, deed: Deed) {
        let Some((meeting, _)) = self.running.values().find(|(meeting, _)| meeting.side == Side::Body) else { return };
        let visit = meeting.together.visit;
        // They had a quarrel the last time, and now they do something together again.
        let makes_up = matches!(deed, Deed::Play | Deed::Chat)
            && bond(all, visit) == Some(Bond::MadeUp)
            && self.made_up.insert((visit, mascot));
        for what in makes_up.then_some(BodyDeed::MadeUp).into_iter().chain(body_deed(deed)) {
            if mascot == meeting.mascot {
                let _ = all.engine.tell(visit, Tell::Body(what)).await;
            } else if let Some(partner) = all.partner(meeting).filter(|_| what != BodyDeed::Petted) {
                has_happened(all, what, &partner, visit);
            }
        }
    }
}

fn body_deed(deed: Deed) -> Option<BodyDeed> {
    match deed {
        Deed::Play => Some(BodyDeed::Played),
        Deed::Stroke => Some(BodyDeed::Petted),
        Deed::Quarrel => Some(BodyDeed::Quarrelled),
        _ => None,
    }
}

fn bond<H: Home>(all: &All<H>, visit: Uuid) -> Option<Bond> {
    all.state()?.visits.iter().find(|known| known.id == visit)?.bond
}

/// Of what can only be once in a visit. False if it knows that already.
fn remember_once<H: Home>(all: &All<H>, event: &Event) -> bool {
    let is_it = |known: &Event| known.visit == event.visit && known.kind == event.kind;
    let knows = all.home.memory(|store| Ok(store.entries()?.iter().any(|entry| is_it(&entry.event)))) == Some(true);
    if !knows {
        all.remember(event, None);
    }
    !knows
}

fn has_happened<H: Home>(all: &All<H>, what: BodyDeed, with: &Partner, visit: Uuid) {
    let event = happened(what, with, visit);
    if what != BodyDeed::MadeUp {
        all.remember(&event, None);
    } else {
        remember_once(all, &event);
    }
}

fn arrival(meeting: &Meeting, with: &Partner) -> Event {
    let (kind, fact) = match meeting.side {
        Side::Head => (Kind::Visited, format!("{}の家に遊びに行った", with.mascot_name)),
        Side::Body => (Kind::Hosted, format!("{}が遊びに来た", with.mascot_name)),
    };
    event(kind, fact, Feeling::Glad, with, meeting.together.visit)
}

fn happened(what: BodyDeed, with: &Partner, visit: Uuid) -> Event {
    let name = &with.mascot_name;
    let (kind, fact, feeling) = match what {
        BodyDeed::Played => (Kind::Played, format!("{name}と遊んだ"), Feeling::Fun),
        BodyDeed::Petted => (Kind::Liked, format!("{name}の家で撫でてもらった"), Feeling::Glad),
        BodyDeed::Quarrelled => (Kind::Quarrelled, format!("{name}とけんかした"), Feeling::Sorry),
        BodyDeed::MadeUp => (Kind::MadeUp, format!("{name}と仲直りした"), Feeling::Glad),
    };
    event(kind, fact, feeling, with, visit)
}

fn event(kind: Kind, fact: String, feeling: Feeling, with: &Partner, visit: Uuid) -> Event {
    Event {
        at: unix_now(),
        kind,
        source: Source::Did,
        who: Who::Myself,
        fact,
        topics: vec!["友達".into(), with.mascot_name.clone()],
        feeling,
        peer: Some(with.mascot),
        visit: Some(visit),
        from: vec![],
    }
}

/// The next thing that the other PC of this visit says. None: it is over.
async fn next(heard: &mut Receiver<Heard>, visit: Uuid) -> Option<(Uuid, Message)> {
    loop {
        match heard.recv().await {
            Ok(Heard { meeting, got }) if meeting.together.visit == visit => return Some((got.id, got.message)),
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return None,
        }
    }
}

/// The own mascot is out. Its head stays here, and speaks when it is asked.
async fn guest<H: Home>(all: &All<H>, meeting: Meeting, with: Partner, mut heard: Receiver<Heard>) {
    let visit = meeting.together.visit;
    let mut talk = Talk::new(with);
    let mut words: Option<String> = None;
    // What it has told, until that was to be seen there.
    let mut told = HashMap::new();
    let mut petted = false;
    let leaves = sleep(all.pace.stays);
    tokio::pin!(leaves);
    loop {
        let (id, message) = tokio::select! {
            () = &mut leaves => return all.engine.end_visit(visit, Why::HadEnough).await,
            next = next(&mut heard, visit) => match next {
                Some(next) => next,
                None => return,
            },
        };
        let to = match message {
            Message::Turn { reply_to } => {
                // Nobody has said anything yet, so this is another talk.
                if reply_to.is_none() {
                    talk.begin_again();
                }
                words.take()
            }
            Message::Say { words: said, .. } => {
                remember(all, &mut talk, &said, visit);
                words = Some(said.text().into());
                continue;
            }
            // Their person. Nothing of that is written down, and it is gone when the visit is over.
            Message::Person { text } => {
                talk.begin_again();
                Some(text.0)
            }
            Message::Shown { say } => {
                if let Some(events) = told.remove(&say) {
                    has_told(all, say, events, &talk);
                }
                continue;
            }
            Message::Body { deed } => {
                if deed == BodyDeed::Played {
                    all.home.memory(|store| store.earns(1, unix_now()));
                }
                // Once is enough for a diary.
                if deed != BodyDeed::Petted || !std::mem::replace(&mut petted, true) {
                    has_happened(all, deed, &talk.with, visit);
                }
                continue;
            }
            Message::Present { things } => {
                take(all, &things, &talk.with, visit).await;
                continue;
            }
            Message::Leave { .. } => return,
            Message::Took { .. } | Message::Hello { .. } | Message::Ready | Message::Pass | Message::Unknown => {
                continue;
            }
        };
        match all.line(&mut talk, to.as_deref(), visit).await {
            Some(line) => {
                let events = line.events().to_vec();
                if let Ok(say) = all.engine.tell_words(line, Some(id)).await {
                    told.insert(say, events);
                }
            }
            None => drop(all.engine.tell(visit, Tell::Pass).await),
        }
    }
}

/// It may take one of these home, and does if it would like to have any.
async fn take<H: Home>(all: &All<H>, offered: &[String], with: &Partner, visit: Uuid) {
    let got = all.home.memory(|store| {
        let Some(thing) = store.takes(offered, unix_now())? else { return Ok(None) };
        store.get_thing(thing, &given(Kind::Got, thing, with, visit))?;
        Ok(Some(thing))
    });
    if let Some(thing) = got.flatten() {
        all.home.changed();
        // If that does not arrive, only the other one does not know of it.
        let _ = all.engine.tell(visit, Tell::Took(thing)).await;
    }
}

fn given(kind: Kind, thing: &Thing, with: &Partner, visit: Uuid) -> Event {
    let how = if kind == Kind::Got { "もらった" } else { "あげた" };
    let fact = format!("{}に{}を{how}", with.mascot_name, thing.name);
    let event = event(kind, fact, Feeling::Glad, with, visit);
    Event { topics: event.topics.iter().cloned().chain([thing.name.into()]).collect(), ..event }
}

fn remember<H: Home>(all: &All<H>, talk: &mut Talk, said: &Words, visit: Uuid) {
    if let Some(event) = talk.hears(said.text(), visit, unix_now()) {
        all.remember(&event, Some(said.text()));
    }
    talk.last.push(said.text().into());
}

fn has_told<H: Home>(all: &All<H>, say: Uuid, events: Vec<anone_mind::EventId>, talk: &Talk) {
    if !events.is_empty() {
        all.home.memory(|store| store.has_told(say, &events, talk.with.person, unix_now()));
        all.home.changed();
    }
}

/// A friend is here. Its head is elsewhere, and both bodies are here.
async fn host<H: Home>(all: &All<H>, meeting: Meeting, with: Partner, mut heard: Receiver<Heard>, is_new: bool) {
    let visit = meeting.together.visit;
    let mut talk = Talk::new(with);
    wait(all, &mut heard, visit, if is_new { all.pace.settles } else { all.pace.pauses }, &mut talk).await;
    for talked in 0..MOST_TALKS {
        talk.begin_again();
        if !talks(all, visit, &mut talk, &mut heard).await {
            return;
        }
        if is_new && talked == 0 {
            let spares = all.home.memory(|store| store.spares()).unwrap_or_default();
            talk.may_take = !spares.is_empty() && all.engine.tell(visit, Tell::Present(spares)).await.is_ok();
        }
        wait(all, &mut heard, visit, all.pace.pauses, &mut talk).await;
    }
    // The person may still have something to say to it.
    wait(all, &mut heard, visit, Duration::from_secs(24 * 3600), &mut talk).await;
}

/// For as long as nobody talks by themselves, the guest still answers the person.
async fn wait<H: Home>(all: &All<H>, heard: &mut Receiver<Heard>, visit: Uuid, long: Duration, talk: &mut Talk) {
    let until = Instant::now() + long;
    loop {
        give_up_on(all).await;
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        let Ok(next) = timeout(left.min(GIVES_UP), next(heard, visit)).await else { continue };
        let Some((id, message)) = next else { return };
        match message {
            Message::Say { words, reply_to } => drop(shows(all, talk, id, &words, reply_to, visit).await),
            // Once, and only what it was asked to.
            Message::Took { thing } if std::mem::take(&mut talk.may_take) => {
                if let Some(thing) = Thing::gift(&thing)
                    && all.home.memory(|store| store.gives(thing)) == Some(true)
                {
                    all.remember(&given(Kind::Gave, thing, &talk.with, visit), None);
                }
            }
            _ => {}
        }
    }
}

/// The guest says something: to the person who has asked it, or to the mascot here. True for the latter.
async fn shows<H: Home>(all: &All<H>, talk: &mut Talk, id: Uuid, words: &Words, to: Option<Uuid>, visit: Uuid) -> bool {
    let turn = to.and_then(|to| all.asked.lock().unwrap().remove(&to));
    let to_person = turn.is_some();
    match turn {
        Some(mut turn) => {
            (turn.answer, turn.status) = (words.text().into(), TurnStatus::Done);
            all.engine.show_turn(turn).await;
        }
        None => {
            all.shows(talk.with.mascot, words.text());
            remember(all, talk, words, visit);
        }
    }
    let _ = all.engine.tell(visit, Tell::Shown { say: id }).await;
    !to_person
}

/// What the guest has not answered in time it never will.
async fn give_up_on<H: Home>(all: &All<H>) {
    let now = unix_now();
    let late: Vec<_> = {
        let mut asked = all.asked.lock().unwrap();
        let late = asked.iter().filter(|(_, turn)| now - turn.at > ANSWER.as_millis() as i64).map(|(id, _)| *id);
        late.collect::<Vec<_>>().into_iter().filter_map(|id| asked.remove(&id)).collect()
    };
    for mut turn in late {
        turn.status = TurnStatus::Failed;
        all.engine.show_turn(turn).await;
    }
}

/// One talk, by turns. False when there is no line any more.
async fn talks<H: Home>(all: &All<H>, visit: Uuid, talk: &mut Talk, heard: &mut Receiver<Heard>) -> bool {
    let Some(own) = all.state().map(|state| state.me.mascot_id) else { return false };
    let mut last: Option<Uuid> = None;
    let mut words: Option<String> = None;
    let mut passed = false;
    for said in 0..MOST_LINES {
        // The guest begins, as it is the one that has come all this way.
        let line = if said % 2 == 0 {
            if all.engine.tell(visit, Tell::Turn { reply_to: last }).await.is_err() {
                return all.meeting(visit).is_some();
            }
            let line = its_line(all, talk, heard, visit).await;
            if let Some((id, text)) = &line {
                (last, words) = (Some(*id), Some(text.clone()));
            }
            line.map(|(_, text)| text)
        } else {
            match all.line(talk, words.take().as_deref(), visit).await {
                None => None,
                Some(line) => {
                    let (events, text) = (line.events().to_vec(), talk.last.last().cloned().unwrap_or_default());
                    let Ok(id) = all.engine.tell_words(line, last).await else {
                        return all.meeting(visit).is_some();
                    };
                    all.shows(own, &text);
                    has_told(all, id, events, talk);
                    last = Some(id);
                    Some(text)
                }
            }
        };
        match line {
            Some(text) => {
                passed = false;
                read(&all.pace, &text).await;
            }
            None if passed => break,
            None => passed = true,
        }
    }
    true
}

async fn its_line<H: Home>(
    all: &All<H>,
    talk: &mut Talk,
    heard: &mut Receiver<Heard>,
    visit: Uuid,
) -> Option<(Uuid, String)> {
    let until = Instant::now() + WAITS;
    loop {
        let wait = until.saturating_duration_since(Instant::now());
        match timeout(wait, next(heard, visit)).await.ok()?? {
            (id, Message::Say { words, reply_to }) => {
                if shows(all, talk, id, &words, reply_to, visit).await {
                    return Some((id, words.text().into()));
                }
            }
            (_, Message::Pass | Message::Leave { .. }) => return None,
            _ => {}
        }
    }
}
