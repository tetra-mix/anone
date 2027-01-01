//! What a mascot has in mind: it chooses something, sets out for it, and takes note of how that went.

use crate::head::{All, Home, greet_friends, unix_now};
use anone_core::{
    Error as Refused,
    types::{Errand, ErrandKind, Mood, State, VisitState},
};
use anone_mind::{End, Goal, GoalKind, Kind, Peer, Situation, candidates, choose, resume};
use anone_peer::Side;
use std::collections::HashMap;
use uuid::Uuid;

const DAY_MS: i64 = 24 * 3_600_000;
/// An errand that the body has not found the time for is dropped after this long.
const ERRAND_MS: i64 = 30 * 60_000;
/// By then this app knows of a visit that it has asked for.
const SETS_OUT_MS: i64 = 30_000;

pub(crate) struct Doing {
    /// In the memory.
    pub(crate) goal: i64,
    pub(crate) kind: GoalKind,
    peer: Option<Uuid>,
    /// None for a visit and for a look at a window, which are no errands of the body here.
    pub(crate) errand: Option<Uuid>,
    /// Where it is going, and since when.
    visit: Option<(Uuid, i64)>,
    until: i64,
}

/// What it has in mind, and how that went lately. Only for as long as the app runs.
#[derive(Default)]
pub(crate) struct Wants {
    pub(crate) mood: Option<Mood>,
    pub(crate) is_busy: bool,
    pub(crate) doing: Option<Doing>,
    /// By friend: how often in a row it came to nothing, and when it last did.
    refused: HashMap<Uuid, (u8, i64)>,
    done: Vec<(Uuid, GoalKind, i64)>,
}

pub(crate) fn end<H: Home>(all: &All<H>, wants: &mut Wants, doing: Doing, how: End) {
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

pub(crate) async fn think<H: Home>(all: &All<H>, wants: &mut Wants) {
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
