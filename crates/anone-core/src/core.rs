use crate::{
    api::Error,
    scene::{Actor, Cue, Cushion, Entrance, Place, Says, Scene},
    types::*,
};
use anone_mind::Together;
use anone_peer::{Call, Side};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};
use uuid::Uuid;

/// The mascot is hidden this much before the server thinks that the lease has ended.
const MARGIN: Duration = Duration::from_millis(500);
/// Before what has failed is tried again. It doubles each time, because the server may have more than enough to do already.
const RETRY: Duration = Duration::from_secs(3);
const LONGEST_RETRY: Duration = Duration::from_secs(30);
/// How long to wait for an answer of a mascot before asking for it. The event that brings it may have been lost.
const LISTENS: Duration = Duration::from_secs(15);
/// How often the server hears what has happened to a mascot. Not more often, because it need not know when exactly.
const TELL_EVERY: Duration = Duration::from_secs(60 * 60);
/// How long the own mascot stays when it has made up its mind to go out, to say goodbye.
const LEAVES: Duration = Duration::from_secs(5);
const UNANSWERED: &str = "ごめん、返事できないみたい";
const MAX_TURNS: usize = 50;

/// Something to ask the server. The driver runs it and brings back the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Job {
    State,
    Claim { mascot: Uuid },
    Renew { mascot: Uuid, epoch: u64 },
    Report { mascot: Uuid, visit: Uuid, action: VisitAction },
    Link { mascot: Uuid, visit: Uuid, action: LinkAction, nonce: Uuid },
    Turns { mascot: Uuid },
    Lived { mascot: Uuid, epoch: u64, news: News },
    Told { visit: Uuid, kind: TaleKind },
}

impl Job {
    /// What it is known by while it runs or waits for another try. There is always more to hear of a mascot, and that makes no other
    /// job of it.
    fn key(self) -> Self {
        match self {
            Self::Lived { mascot, epoch, .. } => Self::Lived { mascot, epoch, news: News::default() },
            job => job,
        }
    }
}

/// What the server hears of a mascot: all of what has happened since the lease began, and how it feels now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct News {
    deeds: Deeds,
    mood: Option<Mood>,
    /// One at a time. The next one only comes when the server knows of this one.
    errand: Option<ErrandDone>,
}

#[derive(Clone, Debug)]
pub enum Answer {
    State(Box<State>),
    Lease(Lease),
    Visit,
    Turns(Vec<Turn>),
    Lived,
    Told,
}

/// What the windows show. Everything in it may be seen by the person at this PC.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub online: bool,
    /// The server does not know this account any more.
    pub rejected: bool,
    /// The server speaks another version, so the app is too old.
    pub outdated: bool,
    pub state: Option<State>,
    /// The mascots that are here right now.
    pub here: Vec<Uuid>,
    pub turns: HashMap<Uuid, Vec<Turn>>,
}

/// Two mascots are together, and this PC can talk to the one at which the head or the body of the guest is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meeting {
    /// What is here: the head of the own mascot, which is out, or the body of a guest.
    pub side: Side,
    /// The friend is the person at the other PC, as the policy wants to know it before anything is told.
    pub together: Together,
    /// The one that lives at the other PC.
    pub mascot: Uuid,
}

/// A connection to another PC that there should be.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub call: Call,
    /// The guest.
    pub mascot: Uuid,
}

struct Held {
    epoch: u64,
    until: Duration,
    renew_at: Duration,
    mood: Option<Mood>,
    /// What it would like to do, and until when.
    errand: Option<(Errand, Duration)>,
}

/// What has happened to a mascot under one lease.
struct Tally {
    mascot: Uuid,
    epoch: u64,
    news: News,
    /// What the server knows of it, and when it is to hear the rest.
    told: News,
    due: Duration,
}

/// All decisions of the app, without clocks, threads or a network: things happen to it, and it says what to do next.
#[derive(Default)]
pub struct Core {
    online: bool,
    rejected: bool,
    outdated: bool,
    state: Option<State>,
    /// The highest revision anyone mentioned.
    revision: u64,
    /// Read the state again whatever its revision.
    stale: bool,
    leases: HashMap<Uuid, Held>,
    /// This and the next two go by `Job::key`.
    running: HashSet<Job>,
    retry_at: HashMap<Job, Duration>,
    /// How many times in a row it has failed.
    failures: HashMap<Job, u32>,
    reported: HashSet<(Uuid, VisitAction)>,
    turns: HashMap<Uuid, Vec<Turn>>,
    /// Since when someone waits for an answer of a mascot, or has last asked for it.
    waits: HashMap<Uuid, Duration>,
    /// The last turn of each mascot that was answered while the app ran.
    heard: HashMap<Uuid, Uuid>,
    /// What a mascot says that someone in the other home gave it to say, and the visit for which a guest has done so. It
    /// does it once.
    note: Option<(Uuid, Says)>,
    told: Option<Uuid>,
    /// What the own mascot has told, and whether the server knows. It is kept for as long as the state still has it.
    tales_told: HashMap<(Uuid, TaleKind), bool>,
    cues: HashMap<Uuid, Cue>,
    cues_given: u64,
    /// The visit for which the own mascot was out while this app ran, so that its return is worth a gesture.
    was_out: Option<Uuid>,
    /// The visit that the own mascot is about to set out for, and since when.
    leaving: Option<(Uuid, Duration)>,
    tallies: Vec<Tally>,
    /// Whether the connections with these nonces are there, or have ended.
    links: HashMap<Uuid, bool>,
    links_reported: HashSet<(Uuid, LinkAction)>,
    /// Who is no friend any more, whether the server knows or not.
    parted: HashSet<Uuid>,
    /// The visits that are to end as soon as the server can be told.
    ending: HashSet<Uuid>,
    /// The visit whose arrival has been shown. A guest that only lost its lease for a while does not arrive again.
    greeted: Option<Uuid>,
}

impl News {
    pub fn of(self, epoch: u64) -> Lived {
        Lived { epoch, deeds: self.deeds, mood: self.mood, errand: self.errand }
    }
}

impl Core {
    pub fn set_online(&mut self, online: bool) {
        self.online = online;
        if online {
            self.retry_at.clear();
            self.failures.clear();
        }
    }

    pub fn saw_revision(&mut self, revision: u64) {
        self.revision = self.revision.max(revision);
    }

    /// Asks for the state again, for example because this app just changed something.
    pub fn refresh(&mut self) {
        self.stale = true;
    }

    pub fn turn_changed(&mut self, turn: Turn) {
        // Without the lease the mascot is not here, and neither is what it says.
        if !self.leases.contains_key(&turn.mascot_id) {
            return;
        }
        // What was said long ago is to be kept secret now. That is nothing new to be read out.
        let known = self.turns.get_mut(&turn.mascot_id).and_then(|turns| turns.iter_mut().find(|t| t.id == turn.id));
        if let Some(known) = known.filter(|known| known.status != TurnStatus::Pending) {
            known.secret |= turn.secret;
            return;
        }
        self.heard.insert(turn.mascot_id, turn.id);
        self.note.take_if(|(teller, _)| *teller == turn.mascot_id);
        let turns = self.turns.entry(turn.mascot_id).or_default();
        match turns.iter_mut().find(|t| t.id == turn.id) {
            // Answers only grow. An older one came late.
            Some(known) if turn.status == TurnStatus::Pending && turn.answer.len() < known.answer.len() => {
                known.secret |= turn.secret;
            }
            Some(known) => *known = Turn { secret: known.secret || turn.secret, ..turn },
            None => turns.push(turn),
        }
        let extra = turns.len().saturating_sub(MAX_TURNS);
        turns.drain(..extra);
    }

    pub fn forget_turns(&mut self, mascot: Uuid) {
        self.heard.remove(&mascot);
        self.note.take_if(|(teller, _)| *teller == mascot);
        self.turns.insert(mascot, Vec::new());
    }

    /// The person turns to a mascot at `now`, in Unix milliseconds. Then it says what it was given to say.
    pub fn attend(&mut self, mascot: Uuid, now: i64) {
        if let Some(Tale { visit_id, host_name, text: Some(text), .. }) = self.message(mascot) {
            let says =
                Says {
                    turn: *visit_id, text: format!("{host_name}から「{text}」"), done: true, at: now, aside: false
                };
            self.tales_told.insert((says.turn, TaleKind::Message), false);
            self.note = Some((mascot, says));
            return;
        }
        let Some(visit) = self.guest().filter(|v| v.mascot_id == mascot && self.told != Some(v.id)) else { return };
        let Some(note) = &visit.note else { return };
        let text = format!("{}から「{note}」", visit.owner_name);
        let says = Says { turn: visit.id, text, done: true, at: now, aside: false };
        self.told = Some(visit.id);
        self.note = Some((mascot, says));
    }

    /// The oldest that the own mascot has brought from someone, if it is here.
    fn message(&self, mascot: Uuid) -> Option<&Tale> {
        let state = self.state.as_ref().filter(|s| s.me.mascot_id == mascot && self.leases.contains_key(&mascot))?;
        self.tales(state).filter(|tale| tale.kind == TaleKind::Message).min_by_key(|tale| tale.at)
    }

    /// What is still to be told.
    fn tales<'a>(&'a self, state: &'a State) -> impl Iterator<Item = &'a Tale> {
        state.tales.iter().filter(|tale| !self.tales_told.contains_key(&(tale.visit_id, tale.kind)))
    }

    /// The own mascot has told something.
    pub fn told(&mut self, visit: Uuid, kind: TaleKind) {
        self.tales_told.entry((visit, kind)).or_default();
    }

    /// Something has happened to a mascot that is here.
    pub fn lived(&mut self, mascot: Uuid, deed: Deed, now: Duration) {
        if let Some(tally) = self.tally(mascot, now) {
            tally.news.deeds.add(deed);
        }
    }

    /// How a mascot that is here feels by now.
    pub fn feels(&mut self, mascot: Uuid, mood: Mood, now: Duration) {
        if let Some(tally) = self.tally(mascot, now) {
            tally.news.mood = Some(mood);
        }
    }

    /// Something has come of what it had in mind. The server hears that at once, or it would tell it to do so again.
    pub fn ran_errand(&mut self, mascot: Uuid, errand: ErrandDone, now: Duration) {
        if let Some(tally) = self.tally(mascot, now) {
            tally.news.errand = Some(errand);
            tally.due = now;
        }
    }

    fn tally(&mut self, mascot: Uuid, now: Duration) -> Option<&mut Tally> {
        let epoch = self.epoch(mascot)?;
        let known = self.tallies.iter().position(|tally| tally.mascot == mascot && tally.epoch == epoch);
        let at = known.unwrap_or_else(|| {
            let (news, due) = (News::default(), now + TELL_EVERY);
            self.tallies.push(Tally { mascot, epoch, news, told: news, due });
            self.tallies.len() - 1
        });
        self.tallies.get_mut(at)
    }

    /// What the server does not know yet.
    pub fn untold(&self) -> impl Iterator<Item = (Uuid, Lived)> {
        let untold = self.tallies.iter().filter(|tally| tally.news != tally.told);
        untold.map(|tally| (tally.mascot, tally.news.of(tally.epoch)))
    }

    /// The next PC is to know how the mascot feels, so the server hears that before the mascot goes on. It is tried once, because
    /// nobody has to wait for it.
    fn takes_along(&self, mascot: Uuid) -> bool {
        let has_failed =
            self.retry_at.keys().any(|job| matches!(job, Job::Lived { mascot: whose, .. } if *whose == mascot));
        let is_untold = |tally: &Tally| tally.mascot == mascot && tally.news != tally.told;
        !has_failed && !self.leases.contains_key(&mascot) && self.tallies.iter().any(is_untold)
    }

    /// While the lease goes on there is no hurry. When it has ended, nothing more is added.
    fn tell(&mut self, now: Duration) -> Vec<Job> {
        let leases = &self.leases;
        let goes_on = |tally: &Tally| leases.get(&tally.mascot).is_some_and(|held| held.epoch == tally.epoch);
        self.tallies.retain(|tally| goes_on(tally) || tally.news != tally.told);
        let due = self.tallies.iter().filter(|tally| tally.news != tally.told && (tally.due <= now || !goes_on(tally)));
        due.map(|tally| Job::Lived { mascot: tally.mascot, epoch: tally.epoch, news: tally.news }).collect()
    }

    pub fn epoch(&self, mascot: Uuid) -> Option<u64> {
        self.leases.get(&mascot).map(|held| held.epoch)
    }

    /// Drops what has ended and returns what to ask the server now. Each job is returned once until `finished`.
    pub fn poll(&mut self, now: Duration) -> Vec<Job> {
        self.leases.retain(|_, held| now < held.until);
        for held in self.leases.values_mut() {
            held.errand.take_if(|(_, until)| *until <= now);
        }
        if self.rejected || self.outdated {
            return Vec::new();
        }

        let mut wanted = Vec::new();
        if self.stale || self.state.as_ref().is_none_or(|s| s.revision < self.revision) {
            wanted.push(Job::State);
        }
        if let Some(state) = &self.state {
            let me = &state.me;
            let trip = state.visits.iter().find(|v| v.mascot_id == me.mascot_id && is_moving(v));
            let stay = state.visits.iter().find(|v| v.host_id == me.user_id && is_moving(v));
            let sets_out = trip.filter(|v| is_leaving(v) && self.leases.contains_key(&me.mascot_id));
            let lingers = sets_out.is_some_and(|visit| {
                if self.leaving.is_none_or(|(id, _)| id != visit.id) {
                    self.leaving = Some((visit.id, now));
                    self.cues_given += 1;
                    self.cues.insert(me.mascot_id, Cue { id: self.cues_given, entrance: Entrance::SetsOut });
                }
                self.leaving.is_some_and(|(_, since)| now < since + LEAVES)
            });
            let here = [
                (trip.is_none_or(is_still_home) || lingers).then_some(me.mascot_id),
                stay.filter(|v| v.state == VisitState::Active).map(|v| v.mascot_id),
            ];
            self.leases.retain(|mascot, _| here.contains(&Some(*mascot)));
            self.turns.retain(|mascot, _| here.contains(&Some(*mascot)) || *mascot == me.mascot_id);
            self.was_out = trip.filter(|v| !is_still_home(v)).map(|v| v.id).or(self.was_out);

            // Each report is made after the lines above took the mascot off the screen.
            let reports = [
                trip.filter(|v| is_leaving(v) && !lingers).map(|v| (v, VisitAction::Hidden)),
                stay.filter(|v| v.state == VisitState::Preparing).map(|v| (v, VisitAction::Ready)),
                stay.filter(|v| v.state == VisitState::Returning).map(|v| (v, VisitAction::Hidden)),
                trip.filter(|v| v.link.is_some() && self.ending.contains(&v.id)).map(|v| (v, VisitAction::Leave)),
                stay.filter(|v| v.state == VisitState::Active && self.ending.contains(&v.id))
                    .map(|v| (v, VisitAction::Dismiss)),
            ];
            for (visit, action) in reports.into_iter().flatten() {
                let is_ready = action != VisitAction::Hidden || !self.takes_along(visit.mascot_id);
                if is_ready && !self.reported.contains(&(visit.id, action)) {
                    wanted.push(Job::Report { mascot: visit.mascot_id, visit: visit.id, action });
                }
            }
            for visit in [trip, stay].into_iter().flatten() {
                let Some(link) = &visit.link else { continue };
                // The server thinks of a connection that this app, which has just started, knows nothing of.
                let is_up = self.links.get(&link.nonce).copied().or(link.up.then_some(false));
                let Some(is_up) = is_up else { continue };
                let action = if is_up { LinkAction::Connected } else { LinkAction::Lost };
                if !self.links_reported.contains(&(link.nonce, action)) {
                    wanted.push(Job::Link { mascot: visit.mascot_id, visit: visit.id, action, nonce: link.nonce });
                }
            }
            for mascot in here.into_iter().flatten() {
                match self.leases.get(&mascot) {
                    // It is as good as gone.
                    _ if lingers && mascot == me.mascot_id => {}
                    None => wanted.push(Job::Claim { mascot }),
                    Some(held) if held.renew_at <= now => wanted.push(Job::Renew { mascot, epoch: held.epoch }),
                    Some(_) => {}
                }
                let turns = self.turns.get(&mascot);
                if turns.is_some_and(|turns| turns.iter().any(|turn| turn.status == TurnStatus::Pending)) {
                    self.waits.entry(mascot).or_insert(now);
                } else {
                    self.waits.remove(&mascot);
                }
                let is_late = self.waits.get(&mascot).is_some_and(|since| *since + LISTENS <= now);
                if self.leases.contains_key(&mascot) && (turns.is_none() || is_late) {
                    wanted.push(Job::Turns { mascot });
                }
            }
        }
        wanted.extend(self.tell(now));
        wanted.extend(
            self.tales_told.iter().filter(|(_, known)| !**known).map(|(&(visit, kind), _)| Job::Told { visit, kind }),
        );
        wanted.retain(|job| {
            let key = job.key();
            !self.running.contains(&key) && self.retry_at.get(&key).is_none_or(|at| *at <= now)
        });
        self.running.extend(wanted.iter().map(|job| job.key()));
        // What goes stale from here on needs another look.
        self.stale &= !wanted.contains(&Job::State);
        wanted
    }

    /// `sent` is the time just before the job was sent. A lease counts from there, because the server started counting later.
    pub fn finished(&mut self, job: Job, answer: Result<Answer, Error>, sent: Duration, now: Duration) {
        let key = job.key();
        self.running.remove(&key);
        self.retry_at.retain(|_, at| *at > now);
        if answer.is_ok() {
            self.failures.remove(&key);
        }
        match (job, answer) {
            (Job::State, Ok(Answer::State(state))) => self.new_state(*state),
            (Job::Claim { mascot } | Job::Renew { mascot, .. }, Ok(Answer::Lease(lease))) => {
                self.new_lease(mascot, lease, sent, now)
            }
            (Job::Report { visit, action, .. }, Ok(_)) => {
                self.reported.insert((visit, action));
                self.refresh();
            }
            (Job::Link { action, nonce, .. }, Ok(_)) => {
                self.links_reported.insert((nonce, action));
                self.refresh();
            }
            (Job::Turns { mascot }, Ok(Answer::Turns(turns))) if self.leases.contains_key(&mascot) => {
                self.waits.remove(&mascot);
                let last = turns.iter().map(|turn| turn.at).max();
                let known: HashSet<_> = turns.iter().map(|turn| turn.id).collect();
                let before = self.turns.insert(mascot, turns).unwrap_or_default();
                // What came by event in the meantime is newer. What the server has no more is gone.
                let newer =
                    before.into_iter().filter(|t| known.contains(&t.id) || last.is_none_or(|last| t.at >= last));
                newer.for_each(|turn| self.turn_changed(turn));
            }
            (Job::Lived { mascot, epoch, news }, Ok(_)) => {
                let told = self.tallies.iter_mut().find(|tally| (tally.mascot, tally.epoch) == (mascot, epoch));
                if let Some(tally) = told {
                    tally.told = news;
                    // Another errand may have come to its end meanwhile.
                    tally.due = if tally.news.errand == news.errand { now + TELL_EVERY } else { now };
                }
            }
            (Job::Told { visit, kind }, Ok(_)) => {
                self.tales_told.insert((visit, kind), true);
                self.refresh();
            }
            // Nobody wants to know, and to ask again would not change that.
            (Job::Lived { mascot, epoch, .. }, Err(Error::Refused(code)))
                if !matches!(code, ErrorCode::Unauthorized | ErrorCode::Internal) =>
            {
                self.tallies.retain(|tally| (tally.mascot, tally.epoch) != (mascot, epoch));
            }
            (Job::Told { visit, kind }, Err(Error::Refused(ErrorCode::NotFound))) => {
                self.tales_told.insert((visit, kind), true);
            }
            (_, Ok(_)) => {}
            (_, Err(Error::Refused(ErrorCode::Unauthorized))) => {
                self.rejected = true;
                self.leases.clear();
            }
            (_, Err(Error::Protocol)) => {
                self.outdated = true;
                self.leases.clear();
            }
            (job, Err(error)) => {
                if let (Job::Renew { mascot, epoch }, Error::Refused(_)) = (job, &error)
                    && self.epoch(mascot) == Some(epoch)
                {
                    self.leases.remove(&mascot);
                }
                // The mascot is somewhere else than this app thinks. And what was to be read again still is.
                if matches!(error, Error::Refused(_)) || job == Job::State {
                    self.refresh();
                }
                let failures = self.failures.entry(key).or_default();
                self.retry_at.insert(key, now + (RETRY * 2u32.pow((*failures).min(8))).min(LONGEST_RETRY));
                *failures += 1;
            }
        }
    }

    fn new_state(&mut self, state: State) {
        if self.state.as_ref().is_some_and(|known| known.revision > state.revision) {
            return;
        }
        self.reported.retain(|(id, _)| state.visits.iter().any(|v| v.id == *id));
        self.ending.retain(|id| state.visits.iter().any(|v| v.id == *id && is_moving(v)));
        self.parted.retain(|id| state.friends.iter().any(|friend| friend.user_id == *id));
        let is_open =
            |nonce: &Uuid| state.visits.iter().any(|v| v.link.as_ref().is_some_and(|link| link.nonce == *nonce));
        self.links.retain(|nonce, _| is_open(nonce));
        self.links_reported.retain(|(nonce, _)| is_open(nonce));
        self.tales_told.retain(|told, _| state.tales.iter().any(|tale| (tale.visit_id, tale.kind) == *told));
        if self.state.as_ref().is_some_and(|known| known.revision < state.revision) {
            // Where the mascots are may be clear now.
            let depends = |job: &Job| matches!(job, Job::Claim { .. } | Job::Report { .. } | Job::Link { .. });
            self.retry_at.retain(|job, _| !depends(job));
            self.failures.retain(|job, _| !depends(job) && self.running.contains(job));
        }
        self.state = Some(state);
    }

    fn new_lease(&mut self, mascot: Uuid, lease: Lease, sent: Duration, now: Duration) {
        let until = sent + Duration::from_millis(lease.valid_for_ms).saturating_sub(MARGIN);
        if until <= now {
            return;
        }
        if self.epoch(mascot).is_some_and(|epoch| epoch > lease.epoch) {
            return;
        }
        let arrives = !self.leases.contains_key(&mascot);
        let is_own = self.state.as_ref().is_some_and(|s| s.me.mascot_id == mascot);
        if arrives {
            self.cues.remove(&mascot);
            let entrance = if is_own { self.was_out.take().map(|_| Entrance::CameHome) } else { self.guest_arrives() };
            if let Some(entrance) = entrance {
                self.cues_given += 1;
                self.cues.insert(mascot, Cue { id: self.cues_given, entrance });
            }
        }
        let renew_at = sent + Duration::from_millis(lease.renew_after_ms);
        // It feels like that when it gets here, and what comes of that is up to where it is.
        let mood = self.leases.get(&mascot).map_or(lease.mood, |held| held.mood);
        let errand = lease.errand.map(|errand| (errand, sent + Duration::from_millis(errand.for_ms)));
        self.leases.insert(mascot, Held { epoch: lease.epoch, until, renew_at, mood, errand });
    }

    fn guest_arrives(&mut self) -> Option<Entrance> {
        let visit = self.guest()?;
        let (id, mascot) = (visit.id, visit.mascot_id);
        if self.greeted.replace(id) == Some(id) {
            return None;
        }
        let state = self.state.as_ref()?;
        let me = state.me.user_id;
        let stayed = |v: &Visit| {
            use CloseReason::*;
            v.state == VisitState::Closed && matches!(v.reason, Some(WentHome | Dismissed | HostOffline))
        };
        let again = state.visits.iter().any(|v| v.mascot_id == mascot && v.host_id == me && stayed(v));
        Some(if again { Entrance::VisitAgain } else { Entrance::FirstVisit })
    }

    // ---- The line to another PC ----

    /// The connections that there should be now. All others are to end at once.
    pub fn lines(&self) -> Vec<Line> {
        let line = |visit: &Visit, side| {
            let link = visit.link.as_ref()?;
            let is_over = self.links.get(&link.nonce) == Some(&false);
            let is_old = link.up && !self.links.contains_key(&link.nonce);
            if is_over || is_old || self.ending.contains(&visit.id) || !self.is_friend(other(visit, side)) {
                return None;
            }
            let call = Call { side, visit: visit.id, epoch: link.epoch, nonce: link.nonce };
            Some(Line { call, mascot: visit.mascot_id })
        };
        self.visits_with_sides().filter_map(|(visit, side)| line(visit, side)).collect()
    }

    /// With whom this PC can talk. What is said to anyone else, or by them, is nobody's business.
    pub fn meetings(&self) -> Vec<Meeting> {
        let lines = self.lines();
        let meets = |visit: &Visit, side| {
            let nonce = visit.link.as_ref()?.nonce;
            let is_up = self.links.get(&nonce) == Some(&true) && lines.iter().any(|line| line.call.nonce == nonce);
            let is_there = match side {
                Side::Head => visit.state == VisitState::Active,
                Side::Body => visit.state == VisitState::Active && self.leases.contains_key(&visit.mascot_id),
            };
            let friend = other(visit, side);
            let mascot = self.state.as_ref()?.friends.iter().find(|known| known.user_id == friend)?.mascot_id;
            let together = Together { visit: visit.id, friend };
            (is_up && is_there).then_some(Meeting { side, together, mascot })
        };
        self.visits_with_sides().filter_map(|(visit, side)| meets(visit, side)).collect()
    }

    /// The visit of the own mascot, if its head is here. It ends when the app closes.
    pub fn away(&self) -> Option<&Visit> {
        let mine = self.visits_with_sides().find(|(visit, side)| *side == Side::Head && visit.link.is_some());
        mine.map(|(visit, _)| visit)
    }

    fn visits_with_sides(&self) -> impl Iterator<Item = (&Visit, Side)> {
        let state = self.state.iter().filter(|_| !self.rejected && !self.outdated);
        state.flat_map(|state| {
            let me = state.me.user_id;
            let side = move |visit: &Visit| if visit.owner_id == me { Side::Head } else { Side::Body };
            let open = state.visits.iter().filter(|v| matches!(v.state, VisitState::Connecting | VisitState::Active));
            open.map(move |visit| (visit, side(visit)))
        })
    }

    fn is_friend(&self, person: Uuid) -> bool {
        let friends = self.state.iter().flat_map(|state| &state.friends);
        !self.parted.contains(&person) && friends.into_iter().any(|friend| friend.user_id == person)
    }

    /// A connection is there, or has ended and does not come back. The server makes a new one of it, if there is time.
    pub fn link_changed(&mut self, nonce: Uuid, is_up: bool) {
        // Once it is over, nothing late changes that.
        self.links.entry(nonce).and_modify(|up| *up &= is_up).or_insert(is_up);
    }

    /// Not a word goes to this person or comes from them any more. `false`: it did not work out with the server.
    pub fn part(&mut self, friend: Uuid, is_so: bool) {
        if is_so {
            self.parted.insert(friend)
        } else {
            self.parted.remove(&friend)
        };
    }

    /// The own mascot comes home, or the guest has to go.
    pub fn end_visit(&mut self, visit: Uuid) {
        self.ending.insert(visit);
    }

    pub fn view(&self) -> View {
        let mut here: Vec<_> = self.leases.keys().copied().collect();
        here.sort();
        View {
            online: self.online,
            rejected: self.rejected,
            outdated: self.outdated,
            state: self.state.clone(),
            here,
            turns: self.turns.clone(),
        }
    }

    pub fn scene(&self) -> Scene {
        let Some(state) = &self.state else { return Scene::default() };
        let me = &state.me;
        let says = |mascot| {
            if let Some((_, says)) = self.note.as_ref().filter(|(teller, _)| *teller == mascot) {
                return Some(says.clone());
            }
            let id = self.heard.get(&mascot)?;
            let turn = self.turns.get(&mascot)?.iter().find(|turn| turn.id == *id)?;
            let failed = turn.status == TurnStatus::Failed;
            let text = if failed { UNANSWERED.into() } else { turn.answer.clone() };
            Some(Says { turn: turn.id, text, done: turn.status != TurnStatus::Pending, at: turn.at, aside: false })
        };
        let actor = |mascot_id: Uuid, place, name: &str, look: &Option<Look>, nature: &Nature| Actor {
            mascot_id,
            place,
            name: name.to_owned(),
            look: look.clone(),
            nature: nature.clone(),
            owner_name: None,
            leaves_at: None,
            bond: Bond::default(),
            fondness: Fondness::default(),
            loose: false,
            thinking: self.turns.get(&mascot_id).is_some_and(|t| t.iter().any(|t| t.status == TurnStatus::Pending)),
            asleep: false,
            says: says(mascot_id),
            cue: self.cues.get(&mascot_id).copied(),
            mood: self.leases.get(&mascot_id).and_then(|held| held.mood),
            errand: self.errand(mascot_id),
        };

        let (mut actors, mut tales) = (Vec::new(), Vec::new());
        if self.leases.contains_key(&me.mascot_id) {
            let own = actor(me.mascot_id, Place::Own, &me.mascot_name, &me.look, &me.nature);
            actors.push(Actor { fondness: me.fondness, loose: me.loose, ..own });
            tales.extend(self.tales(state).cloned());
        }
        let guest = state.visits.iter().find(|v| v.host_id == me.user_id && v.state == VisitState::Active);
        if let Some(visit) = guest.filter(|v| self.leases.contains_key(&v.mascot_id)) {
            let guest = actor(visit.mascot_id, Place::Guest, &visit.mascot_name, &visit.look, &visit.nature);
            actors.push(Actor {
                owner_name: Some(visit.owner_name.clone()),
                leaves_at: visit.deadline,
                bond: visit.bond.unwrap_or_default(),
                loose: visit.loose,
                ..guest
            });
        }

        let is_out = |v: &&Visit| v.mascot_id == me.mascot_id && is_moving(v) && !is_still_home(v);
        let trip = state.visits.iter().find(is_out);
        // It is still to be seen while it says goodbye.
        let trip = trip.filter(|_| !self.leases.contains_key(&me.mascot_id));
        let cushion = trip.map(|v| Cushion { host_name: v.host_name.clone(), called: v.called });
        Scene { actors, cushion, tales }
    }

    /// What it would like to do, unless it has done so already and the server has yet to hear of it.
    fn errand(&self, mascot: Uuid) -> Option<Errand> {
        let (errand, _) = self.leases.get(&mascot)?.errand?;
        let is_over = self.tallies.iter().any(|tally| tally.news.errand.is_some_and(|done| done.id == errand.id));
        // How much longer is a matter of the core, and would make every scene a new one.
        (!is_over).then_some(Errand { for_ms: 0, ..errand })
    }

    /// The stay to end when the app closes.
    pub fn guest(&self) -> Option<&Visit> {
        let state = self.state.as_ref()?;
        state.visits.iter().find(|v| v.host_id == state.me.user_id && v.state == VisitState::Active)
    }
}

/// Who is at the other PC.
fn other(visit: &Visit, side: Side) -> Uuid {
    if side == Side::Head { visit.host_id } else { visit.owner_id }
}

fn is_linked(visit: &Visit) -> bool {
    visit.link.as_ref().is_some_and(|link| link.up)
}

/// Nobody knows yet whether it can get there.
fn is_still_home(visit: &Visit) -> bool {
    visit.state == VisitState::Connecting && !is_linked(visit)
}

/// It is time to say goodbye and go.
fn is_leaving(visit: &Visit) -> bool {
    visit.state == VisitState::Preparing || (visit.state == VisitState::Connecting && is_linked(visit))
}

fn is_moving(visit: &Visit) -> bool {
    visit.state != VisitState::Closed
}

#[cfg(test)]
mod tests;
