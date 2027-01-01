use crate::{
    api::Error,
    scene::{Actor, Cue, Cushion, Entrance, Place, Says, Scene},
    types::*,
};
use anone_mind::Together;
use anone_peer::{Call, Ice, Side};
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
    pub ice: Vec<Ice>,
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
        // One at a time.
        let is_told = |tally: &Tally| {
            self.running.iter().any(
                |job| matches!(job, Job::Lived { mascot, epoch, .. } if (*mascot, *epoch) == (tally.mascot, tally.epoch)),
            )
        };
        let due = due.filter(|tally| !is_told(tally));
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
        wanted.retain(|job| !self.running.contains(job) && self.retry_at.get(job).is_none_or(|at| *at <= now));
        self.running.extend(&wanted);
        // What goes stale from here on needs another look.
        self.stale &= !wanted.contains(&Job::State);
        wanted
    }

    /// `sent` is the time just before the job was sent. A lease counts from there, because the server started counting later.
    pub fn finished(&mut self, job: Job, answer: Result<Answer, Error>, sent: Duration, now: Duration) {
        self.running.remove(&job);
        self.retry_at.retain(|_, at| *at > now);
        if answer.is_ok() {
            self.failures.remove(&job);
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
                if matches!(error, Error::Refused(_)) && job != Job::State {
                    // The mascot is somewhere else than this app thinks.
                    self.refresh();
                }
                let failures = self.failures.entry(job).or_default();
                self.retry_at.insert(job, now + (RETRY * 2u32.pow((*failures).min(8))).min(LONGEST_RETRY));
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
            let entrance =
                if is_own { self.was_out.take().map(|visit| self.comes_home(visit)) } else { self.guest_arrives() };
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

    fn comes_home(&self, visit: Uuid) -> Entrance {
        let brings_pin = self.state.as_ref().is_some_and(|s| s.memories.iter().any(|m| m.visit_id == visit));
        if brings_pin { Entrance::BringsPin } else { Entrance::CameHome }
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
        let again = state.memories.iter().any(|m| m.mascot_id == mascot && m.giver_id == me)
            || state.visits.iter().any(|v| v.mascot_id == mascot && v.host_id == me && stayed(v));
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
            let ice = link.ice.iter().cloned();
            let ice = ice.map(|IceServer { urls, username, credential }| Ice { urls, username, credential });
            Some(Line { call, mascot: visit.mascot_id, ice: ice.collect() })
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
        let actor = |mascot_id: Uuid, place, name: &str, look: &Option<Look>, nature: &Nature, pin| Actor {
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
            pin,
            thinking: self.turns.get(&mascot_id).is_some_and(|t| t.iter().any(|t| t.status == TurnStatus::Pending)),
            asleep: false,
            says: says(mascot_id),
            cue: self.cues.get(&mascot_id).copied(),
            mood: self.leases.get(&mascot_id).and_then(|held| held.mood),
            errand: self.errand(mascot_id),
        };

        let (mut actors, mut tales) = (Vec::new(), Vec::new());
        if self.leases.contains_key(&me.mascot_id) {
            let worn = state.memories.iter().find(|m| m.owner_id == me.user_id && m.worn).map(|m| m.pin);
            let own = actor(me.mascot_id, Place::Own, &me.mascot_name, &me.look, &me.nature, worn);
            actors.push(Actor { fondness: me.fondness, loose: me.loose, ..own });
            tales.extend(self.tales(state).cloned());
        }
        let guest = state.visits.iter().find(|v| v.host_id == me.user_id && v.state == VisitState::Active);
        if let Some(visit) = guest.filter(|v| self.leases.contains_key(&v.mascot_id)) {
            // A guest wears only what the person at this PC gave it. Pins of others stay their secret.
            let given = state.memories.iter().find(|m| m.mascot_id == visit.mascot_id && m.giver_id == me.user_id);
            let pin = visit.pin.or(given.map(|m| m.pin));
            let guest = actor(visit.mascot_id, Place::Guest, &visit.mascot_name, &visit.look, &visit.nature, pin);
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
mod tests {
    use super::*;

    const fn at(seconds: u64) -> Duration {
        Duration::from_secs(1000 + seconds)
    }

    /// Ren's PC. Aki's Mimo is the guest in the first visit.
    fn state() -> State {
        serde_json::from_str(include_str!("../../../packages/contracts/fixtures/state.json")).unwrap()
    }

    fn lease(epoch: u64) -> Lease {
        Lease { epoch, valid_for_ms: 60_000, renew_after_ms: 20_000, mood: None, errand: None }
    }

    /// Answers everything the core asks for, until it is quiet.
    fn run(core: &mut Core, state: &State, now: Duration) -> Vec<Job> {
        let mut asked = Vec::new();
        for _ in 0..10 {
            let jobs = core.poll(now);
            if jobs.is_empty() {
                return asked;
            }
            for job in jobs {
                asked.push(job);
                let answer = match job {
                    Job::State => Answer::State(Box::new(state.clone())),
                    Job::Claim { .. } | Job::Renew { .. } => Answer::Lease(lease(1)),
                    Job::Report { .. } | Job::Link { .. } => Answer::Visit,
                    Job::Turns { .. } => Answer::Turns(Vec::new()),
                    Job::Lived { .. } => Answer::Lived,
                    Job::Told { .. } => Answer::Told,
                };
                core.finished(job, Ok(answer), now, now);
            }
        }
        panic!("the core never stops asking: {asked:?}");
    }

    fn with(state: &State, change: impl FnOnce(&mut Visit)) -> State {
        let mut next = state.clone();
        next.revision += 1;
        change(&mut next.visits[0]);
        next
    }

    fn places(core: &Core) -> Vec<Place> {
        core.scene().actors.iter().map(|a| a.place).collect()
    }

    #[test]
    fn shows_both_mascots_with_leases() {
        let mut core = Core::default();
        assert_eq!(core.scene(), Scene::default());
        run(&mut core, &state(), at(0));
        assert_eq!(places(&core), [Place::Own, Place::Guest]);
        let guest = &core.scene().actors[1];
        assert_eq!((guest.pin, guest.cue.map(|c| c.entrance)), (Some(Pin::PaperPlane), Some(Entrance::VisitAgain)));
    }

    #[test]
    fn what_it_has_told_is_not_told_again() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        let own = state().me.mascot_id;
        let kinds = |core: &Core| core.scene().tales.iter().map(|tale| tale.kind).collect::<Vec<_>>();
        assert_eq!(kinds(&core), [TaleKind::Played, TaleKind::Message]);
        let visit = state().tales[0].visit_id;
        core.told(visit, TaleKind::Played);
        assert_eq!(kinds(&core), [TaleKind::Message], "at once, whatever the server knows");
        core.attend(own, 5);
        let says = core.scene().actors[0].says.clone().unwrap();
        assert_eq!((says.text.as_str(), says.done), ("アキから「また来てね」", true));
        assert_eq!(kinds(&core), []);

        // The state still has them for a while. The server hears it once.
        let told = |asked: &[Job]| asked.iter().filter(|job| matches!(job, Job::Told { .. })).count();
        assert_eq!(told(&run(&mut core, &state(), at(1))), 2);
        assert_eq!((told(&run(&mut core, &state(), at(2))), kinds(&core).len()), (0, 0));
        let mut next = state();
        next.revision += 1;
        next.tales.clear();
        core.refresh();
        run(&mut core, &next, at(3));
        assert!(core.tales_told.is_empty());
    }

    #[test]
    fn a_guest_arrives_once() {
        let mut new = state();
        new.memories.clear();
        new.visits.truncate(1);
        let mut core = Core::default();
        run(&mut core, &new, at(0));
        assert_eq!(core.scene().actors[1].cue.map(|c| c.entrance), Some(Entrance::FirstVisit));
        run(&mut core, &new, at(70));
        assert_eq!(places(&core), [Place::Own, Place::Guest]);
        assert_eq!(core.scene().actors[1].cue, None, "the lease was gone for a while, the guest was not");
    }

    #[test]
    fn hides_before_the_lease_ends_even_when_no_answer_comes() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        assert_eq!(core.poll(at(20)).len(), 2, "both leases are renewed");
        core.poll(at(59));
        assert_eq!(places(&core).len(), 2);
        core.poll(at(59) + Duration::from_millis(500));
        assert_eq!(places(&core), []);
    }

    #[test]
    fn a_lease_counts_from_when_it_was_asked_for() {
        let mut core = Core::default();
        core.finished(Job::State, Ok(Answer::State(Box::new(state()))), at(0), at(0));
        let mascot = state().me.mascot_id;
        core.finished(Job::Claim { mascot }, Ok(Answer::Lease(lease(1))), at(0), at(50));
        assert_eq!(places(&core), [Place::Own]);
        core.poll(at(60));
        assert_eq!(places(&core), []);
        core.finished(Job::Claim { mascot }, Ok(Answer::Lease(lease(2))), at(0), at(70));
        assert_eq!(places(&core), [], "an answer that slept with the PC is worth nothing");
    }

    #[test]
    fn takes_the_guest_off_the_screen_before_it_says_so() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        let next = with(&state(), |v| v.state = VisitState::Returning);
        core.finished(Job::State, Ok(Answer::State(Box::new(next.clone()))), at(1), at(1));
        let jobs = core.poll(at(1));
        let Visit { id: visit, mascot_id: mascot, .. } = next.visits[0];
        assert_eq!(jobs, [Job::Report { mascot, visit, action: VisitAction::Hidden }]);
        assert_eq!(places(&core), [Place::Own]);
        assert!(!core.view().turns.contains_key(&mascot), "the conversation leaves with the guest");
    }

    #[test]
    fn a_guest_takes_its_mood_along() {
        for answer in [Ok(Answer::Lived), Err(Error::Offline)] {
            let mut core = Core::default();
            run(&mut core, &state(), at(0));
            let next = with(&state(), |v| v.state = VisitState::Returning);
            let Visit { id: visit, mascot_id: mascot, .. } = next.visits[0];
            core.feels(mascot, Mood { energy: 9, curiosity: 0, company: 0, space: 0 }, at(1));
            core.finished(Job::State, Ok(Answer::State(Box::new(next.clone()))), at(1), at(1));
            let jobs = core.poll(at(1));
            assert!(matches!(jobs[..], [Job::Lived { .. }]), "{jobs:?}");
            assert_eq!(places(&core), [Place::Own], "it is off the screen already");
            core.finished(jobs[0], answer, at(1), at(2));
            assert_eq!(core.poll(at(2)), [Job::Report { mascot, visit, action: VisitAction::Hidden }]);
        }
    }

    #[test]
    fn a_report_that_got_lost_is_made_again() {
        let mut core = Core::default();
        let next = with(&state(), |v| v.state = VisitState::Preparing);
        core.finished(Job::State, Ok(Answer::State(Box::new(next.clone()))), at(0), at(0));
        let ready = |jobs: &[Job]| jobs.iter().copied().find(|j| matches!(j, Job::Report { .. }));
        let job = ready(&core.poll(at(0))).unwrap();
        assert_eq!(ready(&core.poll(at(0))), None, "one at a time");
        core.finished(job, Err(Error::Offline), at(0), at(1));
        assert_eq!(ready(&core.poll(at(2))), None);
        assert_eq!(ready(&core.poll(at(4))), Some(job));
        core.finished(job, Ok(Answer::Visit), at(4), at(4));
        assert_eq!(ready(&core.poll(at(60))), None);
    }

    #[test]
    fn the_owner_sees_a_cushion_and_then_a_greeting() {
        // The same visit from Aki's PC.
        let mut away = state();
        away.me = Me {
            user_id: away.visits[0].owner_id,
            name: "アキ".into(),
            mascot_id: away.visits[0].mascot_id,
            mascot_name: "ミモ".into(),
            look: away.visits[0].look.clone(),
            nature: away.visits[0].nature.clone(),
            fondness: Fondness::Plain,
            loose: false,
            rest_until: None,
            remembers: None,
            answers_by: None,
        };
        let mut core = Core::default();
        run(&mut core, &away, at(0));
        assert_eq!(places(&core), []);
        assert_eq!(core.scene().cushion.unwrap().host_name, "レン");

        let home = with(&away, |v| v.state = VisitState::Closed);
        core.saw_revision(home.revision);
        run(&mut core, &home, at(1));
        let scene = core.scene();
        assert_eq!(scene.cushion, None);
        assert_eq!(scene.actors[0].cue.map(|c| c.entrance), Some(Entrance::CameHome));
        assert_eq!(scene.actors[0].pin, Some(Pin::Star));
    }

    #[test]
    fn it_says_goodbye_before_it_goes() {
        let mut home = state();
        home.visits.clear();
        let mut core = Core::default();
        run(&mut core, &home, at(0));
        let mut leaves = state();
        leaves.revision += 1;
        leaves.visits.truncate(1);
        let visit = &mut leaves.visits[0];
        std::mem::swap(&mut visit.owner_id, &mut visit.host_id);
        (visit.mascot_id, visit.state) = (home.me.mascot_id, VisitState::Preparing);
        core.saw_revision(leaves.revision);
        assert_eq!(run(&mut core, &leaves, at(18)), [Job::State]);
        assert_eq!(core.scene().actors[0].cue.map(|c| c.entrance), Some(Entrance::SetsOut));
        // Its lease would have to be renewed now, but it is as good as gone.
        assert_eq!((run(&mut core, &leaves, at(22)), core.scene().cushion), (Vec::new(), None));
        let jobs = core.poll(at(23));
        assert!(matches!(jobs[..], [Job::Report { action: VisitAction::Hidden, .. }]), "{jobs:?}");
        assert_eq!(places(&core), []);
        assert!(core.scene().cushion.is_some());
    }

    /// Aki's PC, whose mascot would like to see Ren. Both have brains of their own.
    fn sets_out(up: bool) -> State {
        let mut state = state();
        let visit = &mut state.visits[0];
        let nonce = Uuid::from_u128(70);
        (visit.state, visit.deadline) = (VisitState::Connecting, None);
        visit.link = Some(LinkTo { epoch: 4, nonce, up, ice: Vec::new() });
        state.me.user_id = visit.owner_id;
        state.me.mascot_id = visit.mascot_id;
        state.friends[0].user_id = visit.host_id;
        state.friends[0].mascot_id = Uuid::from_u128(4);
        state.visits.truncate(1);
        state
    }

    fn link_jobs(jobs: &[Job]) -> Vec<LinkAction> {
        jobs.iter().filter_map(|job| if let Job::Link { action, .. } = job { Some(*action) } else { None }).collect()
    }

    #[test]
    fn it_stays_until_both_pcs_have_found_each_other() {
        let mut core = Core::default();
        let asked = run(&mut core, &sets_out(false), at(0));
        assert!(!asked.iter().any(|job| matches!(job, Job::Report { .. })), "{asked:?}");
        assert_eq!((places(&core), core.scene().cushion, core.lines().len()), (vec![Place::Own], None, 1));
        let nonce = Uuid::from_u128(70);
        core.link_changed(nonce, true);
        assert_eq!(link_jobs(&run(&mut core, &sets_out(false), at(1))), [LinkAction::Connected]);
        assert_eq!(core.meetings(), [], "it is not there yet");

        let mut next = sets_out(true);
        next.revision += 1;
        core.saw_revision(next.revision);
        run(&mut core, &next, at(2));
        assert_eq!(core.scene().actors[0].cue.map(|cue| cue.entrance), Some(Entrance::SetsOut));
        let asked = run(&mut core, &next, at(7));
        assert!(asked.iter().any(|job| matches!(job, Job::Report { action: VisitAction::Hidden, .. })), "{asked:?}");
        assert!(core.scene().cushion.is_some());
        next.visits[0].state = VisitState::Active;
        next.revision += 1;
        core.saw_revision(next.revision);
        run(&mut core, &next, at(8));
        let visit = &next.visits[0];
        let together = Together { visit: visit.id, friend: visit.host_id };
        assert_eq!(core.meetings(), [Meeting { side: Side::Head, together, mascot: Uuid::from_u128(4) }]);

        // They part, and that counts at once, whatever the server knows.
        core.part(visit.host_id, true);
        assert_eq!((core.meetings(), core.lines()), (vec![], vec![]));
        core.part(visit.host_id, false);
        assert_eq!(core.meetings().len(), 1);
        core.link_changed(nonce, false);
        core.link_changed(nonce, true);
        assert_eq!((core.meetings(), core.lines()), (vec![], vec![]), "what is over is over");
        assert_eq!(link_jobs(&core.poll(at(9))), [LinkAction::Lost]);
    }

    #[test]
    fn a_connection_from_before_the_app_started_is_no_connection() {
        let mut core = Core::default();
        let mut there = sets_out(true);
        there.visits[0].state = VisitState::Active;
        assert_eq!(link_jobs(&run(&mut core, &there, at(0))), [LinkAction::Lost]);
        assert_eq!(core.lines(), []);
        // The server has made a new one of it.
        there.revision += 1;
        there.visits[0].link = Some(LinkTo { epoch: 4, nonce: Uuid::from_u128(71), up: false, ice: Vec::new() });
        core.saw_revision(there.revision);
        assert_eq!(link_jobs(&run(&mut core, &there, at(1))), []);
        assert_eq!(core.lines()[0].call.nonce, Uuid::from_u128(71));
    }

    #[test]
    fn a_visit_that_is_to_end_is_asked_for_until_the_server_knows() {
        let mut core = Core::default();
        let mut there = sets_out(false);
        there.visits[0].state = VisitState::Active;
        run(&mut core, &there, at(0));
        core.end_visit(there.visits[0].id);
        assert_eq!(core.lines(), []);
        let leaves =
            |jobs: Vec<Job>| jobs.into_iter().find(|job| matches!(job, Job::Report { action: VisitAction::Leave, .. }));
        let job = leaves(core.poll(at(1))).unwrap();
        core.finished(job, Err(Error::Offline), at(1), at(1));
        assert_eq!(leaves(core.poll(at(5))), Some(job));
    }

    #[test]
    fn a_lost_lease_hides_at_once_and_reads_the_state() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        let mascot = state().me.mascot_id;
        core.finished(Job::Renew { mascot, epoch: 1 }, Err(Error::Refused(ErrorCode::LeaseLost)), at(20), at(20));
        assert_eq!(places(&core), [Place::Guest]);
        assert!(core.poll(at(20)).contains(&Job::State));
    }

    #[test]
    fn a_change_during_a_read_is_read_again() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        core.refresh();
        assert_eq!(core.poll(at(1)), [Job::State]);
        core.saw_revision(state().revision + 1);
        core.finished(Job::State, Ok(Answer::State(Box::new(state()))), at(1), at(1));
        assert_eq!(core.poll(at(1)), [Job::State]);
        core.refresh();
        core.finished(Job::State, Ok(Answer::State(Box::new(with(&state(), |_| {})))), at(1), at(1));
        assert_eq!(core.poll(at(1)), [Job::State]);
    }

    #[test]
    fn answers_only_grow() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        let turn = |answer: &str, status| Turn {
            id: Uuid::nil(),
            mascot_id: state().me.mascot_id,
            prompt: "ねえ".into(),
            answer: answer.into(),
            status,
            secret: false,
            at: 0,
        };
        let shown = |core: &Core| core.view().turns[&state().me.mascot_id][0].clone();
        core.turn_changed(turn("うん、", TurnStatus::Pending));
        assert!(core.scene().actors[0].thinking);
        core.turn_changed(turn("う", TurnStatus::Pending));
        assert_eq!(shown(&core).answer, "うん、");
        core.turn_changed(turn("うん、聞いてるよ。", TurnStatus::Done));
        core.turn_changed(turn("うん、聞いて", TurnStatus::Pending));
        assert_eq!(shown(&core), turn("うん、聞いてるよ。", TurnStatus::Done));
        assert!(!core.scene().actors[0].thinking);
        let says = core.scene().actors[0].says.clone().unwrap();
        assert_eq!((says.text.as_str(), says.done), ("うん、聞いてるよ。", true));
        // It is marked as a secret afterwards, and an older event does not undo that.
        core.turn_changed(Turn { id: Uuid::from_u128(77), ..turn("それで？", TurnStatus::Done) });
        core.turn_changed(Turn { secret: true, ..turn("", TurnStatus::Done) });
        core.turn_changed(turn("", TurnStatus::Done));
        assert_eq!(shown(&core), Turn { secret: true, ..turn("うん、聞いてるよ。", TurnStatus::Done) });
        assert_eq!(core.scene().actors[0].says.clone().unwrap().text, "それで？", "nothing old is said again");
        core.forget_turns(state().me.mascot_id);
        assert_eq!(core.scene().actors[0].says, None);
    }

    #[test]
    fn an_answer_that_was_lost_is_asked_for() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        let mascot_id = state().me.mascot_id;
        let turn = |id, status, answer: &str| Turn {
            id: Uuid::from_u128(id),
            mascot_id,
            prompt: "ねえ".into(),
            answer: answer.into(),
            status,
            secret: false,
            at: id as i64,
        };
        core.turn_changed(turn(1, TurnStatus::Done, "うん"));
        core.turn_changed(turn(2, TurnStatus::Pending, ""));
        let asks = |core: &mut Core, now| core.poll(now).contains(&Job::Turns { mascot: mascot_id });
        assert!(!asks(&mut core, at(1)));
        assert!(!asks(&mut core, at(15)));
        assert!(asks(&mut core, at(16)));
        // The first one was taken back meanwhile.
        let turns = vec![turn(2, TurnStatus::Done, "聞いてるよ")];
        core.finished(Job::Turns { mascot: mascot_id }, Ok(Answer::Turns(turns)), at(16), at(16));
        let own = &core.scene().actors[0];
        assert_eq!((own.thinking, own.says.as_ref().map(|says| says.text.as_str())), (false, Some("聞いてるよ")));
        assert_eq!(core.view().turns[&mascot_id].len(), 1);
        assert!(!asks(&mut core, at(40)));
    }

    #[test]
    fn what_fails_is_tried_less_and_less_often() {
        let mut core = Core::default();
        let mut tries = Vec::new();
        for second in 0..200 {
            if core.poll(at(second)).contains(&Job::State) {
                tries.push(second);
                core.finished(Job::State, Err(Error::Offline), at(second), at(second));
            }
        }
        assert_eq!(tries, [0, 3, 9, 21, 45, 75, 105, 135, 165, 195]);
        core.set_online(true);
        assert_eq!(core.poll(at(200)), [Job::State]);
        core.finished(Job::State, Err(Error::Offline), at(200), at(200));
        assert_eq!(core.poll(at(203)), [Job::State]);
    }

    #[test]
    fn a_note_goes_on_while_the_other_one_answers() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        let (own, guest) = (state().me.mascot_id, state().visits[0].mascot_id);
        core.attend(guest, 1);
        core.forget_turns(own);
        assert!(core.scene().actors[1].says.is_some());
        core.forget_turns(guest);
        assert!(core.scene().actors[1].says.is_none());
    }

    #[test]
    fn a_guest_says_its_note_once() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        let says = |core: &Core| core.scene().actors[1].says.clone().map(|says| says.text);
        assert_eq!(says(&core), None, "nobody has asked yet");
        let guest = state().visits[0].mascot_id;
        core.attend(guest, 1);
        assert_eq!(says(&core).as_deref(), Some("アキから「紙飛行機の続き、気になってるんだって」"));
        core.forget_turns(guest);
        core.attend(guest, 2);
        assert_eq!(says(&core), None);
    }

    #[test]
    fn tells_what_was_lived_every_hour_and_when_the_mascot_leaves() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        let mascot = state().me.mascot_id;
        let told = |jobs: Vec<Job>| jobs.into_iter().find(|job| matches!(job, Job::Lived { .. }));
        core.lived(mascot, Deed::Stroke, at(1));
        core.lived(Uuid::from_u128(9), Deed::Stroke, at(1));
        assert_eq!(core.untold().count(), 1, "nobody else is here");
        assert_eq!(told(core.poll(at(10))), None);
        // The lease goes on for an hour.
        for minute in 1..=60 {
            core.new_lease(mascot, lease(1), at(minute * 60 - 30), at(minute * 60 - 30));
        }
        let strokes = |strokes| {
            let news = News { deeds: Deeds { strokes, ..Deeds::default() }, ..News::default() };
            Job::Lived { mascot, epoch: 1, news }
        };
        assert_eq!(told(core.poll(at(3601))), Some(strokes(1)));
        core.lived(mascot, Deed::Stroke, at(3602));
        assert_eq!(told(core.poll(at(3602))), None, "one at a time");
        core.finished(strokes(1), Err(Error::Offline), at(3601), at(3603));
        assert_eq!(told(core.poll(at(3604))), Some(strokes(2)));
        core.finished(strokes(2), Ok(Answer::Lived), at(3604), at(3604));
        core.lived(mascot, Deed::Stroke, at(3605));
        assert_eq!(told(core.poll(at(3606))), None);
        // The lease ends, and with it the hour.
        assert_eq!(told(core.poll(at(3700))), Some(strokes(3)));
        core.finished(strokes(3), Err(Error::Refused(ErrorCode::NotFound)), at(3700), at(3700));
        assert_eq!(told(core.poll(at(3800))), None);
        assert_eq!(core.untold().count(), 0);
    }

    #[test]
    fn it_feels_as_it_did_at_the_last_pc_and_takes_that_along() {
        let mut core = Core::default();
        let mascot = state().me.mascot_id;
        let mood = |energy| Mood { energy, curiosity: 50, company: 40, space: 0 };
        core.finished(Job::State, Ok(Answer::State(Box::new(state()))), at(0), at(0));
        core.feels(mascot, mood(1), at(0));
        assert_eq!(core.untold().count(), 0, "it is not here yet");
        core.new_lease(mascot, Lease { mood: Some(mood(20)), ..lease(1) }, at(0), at(0));
        core.new_lease(mascot, lease(1), at(20), at(20));
        assert_eq!(core.scene().actors[0].mood, Some(mood(20)), "the lease only goes on");
        core.feels(mascot, mood(30), at(30));
        assert_eq!(core.scene().actors[0].mood, Some(mood(20)), "that is up to the stage from here on");
        let lived = |jobs: Vec<Job>| jobs.into_iter().find(|job| matches!(job, Job::Lived { .. }));
        assert_eq!(lived(core.poll(at(31))), None);
        let news = News { mood: Some(mood(30)), ..News::default() };
        assert_eq!(lived(core.poll(at(100))), Some(Job::Lived { mascot, epoch: 1, news }));
    }

    #[test]
    fn an_errand_is_there_until_it_is_run_or_too_late() {
        let mut core = Core::default();
        let mascot = state().me.mascot_id;
        core.finished(Job::State, Ok(Answer::State(Box::new(state()))), at(0), at(0));
        let errand = |id, for_ms| Errand { id: Uuid::from_u128(id), kind: ErrandKind::Rest, with: None, for_ms };
        let renew = |core: &mut Core, id, for_ms, seconds| {
            let lease = Lease { errand: Some(errand(id, for_ms)), ..lease(1) };
            core.new_lease(mascot, lease, at(seconds), at(seconds));
        };
        renew(&mut core, 1, 30_000, 0);
        let scene = core.scene();
        assert_eq!(scene.actors[0].errand, Some(errand(1, 0)));
        renew(&mut core, 1, 10_000, 20);
        assert_eq!(core.scene(), scene, "that some time has passed is nothing to show");
        core.poll(at(30));
        assert_eq!(core.scene().actors[0].errand, None);

        renew(&mut core, 2, 60_000, 31);
        let done = ErrandDone { id: Uuid::from_u128(2), how: ErrandEnd::Done };
        core.ran_errand(mascot, done, at(32));
        assert_eq!(core.scene().actors[0].errand, None);
        let job = core.poll(at(32)).into_iter().find(|job| matches!(job, Job::Lived { .. }));
        let news = News { errand: Some(done), ..News::default() };
        assert_eq!(job, Some(Job::Lived { mascot, epoch: 1, news }), "the server hears it at once");
        core.finished(job.unwrap(), Ok(Answer::Lived), at(32), at(33));
        // This was on its way before the server knew.
        renew(&mut core, 2, 50_000, 34);
        assert_eq!(core.scene().actors[0].errand, None);
        renew(&mut core, 3, 50_000, 35);
        assert_eq!(core.scene().actors[0].errand, Some(errand(3, 0)));
        assert!(!core.poll(at(36)).iter().any(|job| matches!(job, Job::Lived { .. })));
    }

    #[test]
    fn stops_when_the_account_is_gone() {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        core.finished(Job::State, Err(Error::Refused(ErrorCode::Unauthorized)), at(1), at(1));
        assert_eq!(places(&core), []);
        assert!(core.poll(at(100)).is_empty());
        assert!(core.view().rejected);
    }
}
