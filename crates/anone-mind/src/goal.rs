//! What a mascot would like to do next. Rules decide that: no model that fits on a PC was better at it.

use crate::{
    event::{EventId, Feeling, Kind, Source, Who, names},
    policy::Share,
    store::{Entry, Error, Store},
};
use rusqlite::params;
use uuid::Uuid;

pub const MOST_GOALS: usize = 3;
const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;
/// The same with the same one is for another day.
const ENOUGH_MS: i64 = 12 * HOUR_MS;
const MOST_VISITS: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GoalKind {
    Rest,
    Explore,
    Visit,
    Play,
    Talk,
    Observe,
    /// Nothing in particular, which is as good as the others.
    Idle,
}

names!(GoalKind {
    Rest = "rest",
    Explore = "explore",
    Visit = "visit",
    Play = "play",
    Talk = "talk",
    Observe = "observe",
    Idle = "idle",
});

/// How a goal came to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    /// It did not work, or the other one did not want to.
    Failed,
    /// The person has stopped it, or it may not do that any more.
    Cancelled,
    Expired,
}

names!(End { Done = "done", Failed = "failed", Cancelled = "cancelled", Expired = "expired" });

#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    pub kind: GoalKind,
    /// The mascot to do it with.
    pub peer: Option<Uuid>,
    pub because: Vec<EventId>,
    pub not_before: i64,
    pub expires_at: i64,
}

/// A friend, as far as it matters for what to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    pub mascot: Uuid,
    pub person: Uuid,
    /// From 0 to 100.
    pub closeness: u8,
    /// They would let it in right now.
    pub is_open: bool,
    /// They are together already.
    pub is_here: bool,
    /// How often in a row they did not want to, and when they last did not.
    pub refused: u8,
    pub refused_at: i64,
    /// When they last did each thing together.
    pub done: Vec<(GoalKind, i64)>,
}

#[derive(Clone, Debug)]
pub struct Situation {
    pub now: i64,
    /// From 0 to 23, where the person is.
    pub hour: u8,
    /// From 0 to 100.
    pub energy: u8,
    /// How much it would like to have to do with someone right now.
    pub sociability: u8,
    pub curiosity: u8,
    /// The person has their hands on the keys.
    pub is_busy: bool,
    pub visits_today: u32,
    /// There is a window that it may look at.
    pub can_observe: bool,
    pub peers: Vec<Peer>,
    pub open: Vec<Goal>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub kind: GoalKind,
    pub peer: Option<Uuid>,
    pub because: Vec<EventId>,
    /// How much it is drawn to that by itself.
    pub draws: f32,
}

/// Whether it could do that now, and may.
pub fn is_possible(kind: GoalKind, peer: Option<Uuid>, now: &Situation) -> bool {
    let takes_two = matches!(kind, GoalKind::Visit | GoalKind::Play | GoalKind::Talk);
    if takes_two != peer.is_some() {
        return false;
    }
    if now.open.len() >= MOST_GOALS && kind != GoalKind::Idle {
        return false;
    }
    if now.open.iter().any(|goal| goal.kind == kind && goal.peer == peer) {
        return false;
    }
    let Some(peer) = peer else {
        return kind != GoalKind::Observe || (now.can_observe && !now.peers.iter().any(|p| p.is_here));
    };
    let Some(peer) = now.peers.iter().find(|known| known.mascot == peer) else { return false };
    let waits = match peer.refused {
        0 => 0,
        1 => HOUR_MS,
        2 => 4 * HOUR_MS,
        _ => 24 * HOUR_MS,
    };
    let had_enough = peer.done.iter().any(|(done, at)| *done == kind && now.now - at < ENOUGH_MS);
    let there = match kind {
        GoalKind::Visit => peer.is_open && !peer.is_here && now.visits_today < MOST_VISITS,
        _ => peer.is_here,
    };
    there && !had_enough && now.now - peer.refused_at >= waits
}

/// What it could do, with what makes it want to, the most attractive first. To do nothing in particular is always there.
pub fn candidates(now: &Situation, memories: &[Entry]) -> Vec<Candidate> {
    let mut all = vec![Candidate { kind: GoalKind::Idle, peer: None, because: vec![], draws: 0.35 }];
    let tired = f32::from(100 - now.energy.min(100)) / 100.0;
    let is_night = now.hour >= 23 || now.hour < 6;
    let hushed = if now.is_busy { 0.5 } else { 1.0 };
    let mut add = |kind, peer, because, draws| {
        if is_possible(kind, peer, now) {
            all.push(Candidate { kind, peer, because, draws });
        }
    };
    add(GoalKind::Rest, None, vec![], 1.3 * tired * tired + if is_night { 0.35 } else { 0.0 });
    add(GoalKind::Explore, None, vec![], (1.0 - tired) * (0.2 + 0.004 * f32::from(now.curiosity)));
    // There is seldom something to look at, and then it beats doing nothing, unless it is tired or the person is busy.
    add(GoalKind::Observe, None, vec![], (1.0 - tired) * (0.5 + 0.003 * f32::from(now.curiosity)) * hushed);
    for peer in &now.peers {
        let about: Vec<&Entry> = memories.iter().filter(|entry| is_about(entry, peer)).take(3).collect();
        let mut because: Vec<EventId> = about.iter().map(|entry| entry.id).collect();
        let mut pull: f32 = about.iter().map(|entry| pull(entry, now.now)).sum();
        if let Some((news, theirs)) = something_to_tell(memories, peer, now.now) {
            pull += 0.5;
            because.retain(|id| ![news, theirs].contains(id));
            because.splice(0..0, [news, theirs]);
        }
        let drawn = 0.1 + 0.003 * f32::from(now.sociability) + 0.003 * f32::from(peer.closeness) + pull;
        let awake = (1.0 - tired) * if is_night { 0.5 } else { 1.0 };
        // It does not go to see someone for no reason at all.
        if !because.is_empty() {
            add(GoalKind::Visit, Some(peer.mascot), because.clone(), drawn * awake);
        }
        add(GoalKind::Play, Some(peer.mascot), because.clone(), drawn * awake * 0.9);
        add(GoalKind::Talk, Some(peer.mascot), because, drawn * hushed * 0.95 * (1.0 - 0.5 * tired));
    }
    all.sort_by(|a, b| b.draws.total_cmp(&a.draws));
    all
}

fn is_about(entry: &Entry, peer: &Peer) -> bool {
    entry.event.peer == Some(peer.mascot)
        || entry.event.who == Who::Mascot(peer.mascot)
        || entry.event.who == Who::Friend(peer.person)
}

/// Something new that has to do with what they have talked about: its person has painted something blue, and blue is what they like.
fn something_to_tell(memories: &[Entry], peer: &Peer, now: i64) -> Option<(EventId, EventId)> {
    let is_news = |entry: &&Entry| {
        matches!(entry.event.source, Source::Seen | Source::Did)
            // It would get there and have nothing to say.
            && !matches!(entry.share, Share::Blocked | Share::Private)
            && !is_about(entry, peer)
            && now - entry.event.at < DAY_MS
    };
    // The first topic only says what kind of thing it is.
    let things = |entry: &Entry| entry.event.topics.iter().skip(1).cloned().collect::<Vec<_>>();
    memories.iter().filter(is_news).find_map(|news| {
        let named = things(news);
        let theirs = memories.iter().filter(|entry| is_about(entry, peer) && entry.event.source == Source::Heard);
        let of_it = theirs.into_iter().find(|entry| things(entry).iter().any(|thing| named.contains(thing)))?;
        Some((news.id, of_it.id))
    })
}

/// Whether something makes it want to see them, or keeps it away.
fn pull(entry: &Entry, now: i64) -> f32 {
    let days = (now - entry.event.at).max(0) as f32 / DAY_MS as f32;
    let fresh = 0.5_f32.powf(days / 5.0);
    let felt = match (entry.event.kind, entry.event.feeling) {
        (Kind::Quarrelled, _) => -0.6,
        (Kind::Refused, _) => -0.2,
        (_, Feeling::Fun | Feeling::Glad | Feeling::Curious) => 0.3,
        (_, Feeling::Sorry) => 0.1,
        _ => 0.1,
    };
    felt * fresh
}

/// What to take up again of that which something has interrupted: whatever still makes sense now, the most attractive first. Nobody
/// knows what has changed meanwhile, so it starts over.
pub fn resume<'a>(waiting: &'a [(i64, Goal)], candidates: &[Candidate]) -> Option<&'a (i64, Goal)> {
    let still = candidates.iter().take_while(|candidate| candidate.kind != GoalKind::Idle);
    still.filter_map(|wish| waiting.iter().find(|(_, goal)| (goal.kind, goal.peer) == (wish.kind, wish.peer))).next()
}

/// What the rules pick.
pub fn choose(candidates: &[Candidate]) -> Option<&Candidate> {
    candidates.iter().max_by(|a, b| a.draws.total_cmp(&b.draws))
}

impl Store {
    pub fn plan_for(&mut self, goal: &Goal) -> Result<i64, Error> {
        let tx = self.sql.transaction()?;
        tx.execute(
            "insert into goals (kind, peer, state, not_before, expires_at) values (?, ?, 'planned', ?, ?)",
            params![goal.kind.name(), goal.peer.map(|id| id.to_string()), goal.not_before, goal.expires_at],
        )?;
        let id = tx.last_insert_rowid();
        for event in &goal.because {
            tx.execute("insert into goal_from values (?, ?)", params![id, event.0])?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// Those that it still has in mind: what it is doing, and what was interrupted, also by the end of the app.
    pub fn goals(&self, now: i64) -> Result<Vec<(i64, Goal)>, Error> {
        let mut query = self.sql.prepare_cached(
            "select id, kind, peer, not_before, expires_at from goals where ended_at is null and expires_at > ? order by id",
        )?;
        let rows: Vec<(i64, String, Option<String>, i64, i64)> = query
            .query_map([now], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))?
            .collect::<Result<_, _>>()?;
        let mut from = self.sql.prepare_cached("select event from goal_from where goal = ?")?;
        let mut goals = Vec::new();
        for (id, kind, peer, not_before, expires_at) in rows {
            let because = from.query_map([id], |row| row.get(0).map(EventId))?.collect::<Result<_, _>>()?;
            let Some(kind) = GoalKind::named(&kind) else { continue };
            goals.push((id, Goal { kind, peer: peer.and_then(|id| id.parse().ok()), because, not_before, expires_at }));
        }
        Ok(goals)
    }

    /// Drops those that have waited for too long.
    pub fn expire_goals(&mut self, now: i64) -> Result<(), Error> {
        let sql = "update goals set state = ?, ended_at = ? where ended_at is null and expires_at <= ?";
        self.sql.execute(sql, params![End::Expired.name(), now, now])?;
        Ok(())
    }

    /// It is over, one way or the other.
    pub fn end_goal(&mut self, id: i64, how: End, now: i64) -> Result<(), Error> {
        let sql = "update goals set state = ?, ended_at = ? where id = ? and ended_at is null";
        self.sql.execute(sql, params![how.name(), now, id])?;
        Ok(())
    }
}
