//! What a mascot tells the person by itself, and how it looks at them now and then.

use super::*;

/// Between two things that it tells by itself, and that it is asked for.
const TELLS_ON: Duration = Duration::from_secs(60);
const TELLS_MORE: Duration = Duration::from_secs(6);
/// How one that is attached to the person looks at them.
const GREETS: [&str; 2] = ["EyeSmile", "Wink"];

impl Director {
    /// A guest with a loose tongue says so itself, before anyone has told it anything.
    pub(super) fn own_up(&mut self, now: Instant) {
        let is_spoken_to = self.heeded.is_some_and(|(place, _)| place == Place::Guest);
        let waits =
            self.unseen || self.line.is_some() || self.is_read || self.is_moving() || self.hushed && !is_spoken_to;
        if waits || self.owns_up.take_if(|at| now >= *at).is_none() {
            return;
        }
        self.glance(Place::Guest, Toward::Person, now, GLANCES);
        self.say(Place::Guest, lines::LOOSE_TONGUE.into(), false, now);
    }

    /// The own mascot tells the person something of where it was, if it has a mind to and they have time.
    pub(super) fn tell(&mut self, now: Instant) {
        let is_asked = self.heeded.is_some_and(|(place, _)| place == Place::Own);
        if self.unseen
            || self.tells_at.is_none_or(|at| now < at)
            || self.line.is_some()
            || self.is_read
            || self.is_moving()
            || self.typed.is_some_and(|at| now < at + TYPES)
            || self.room.is_engaged(Place::Own)
            || !is_asked && (self.hushed || self.heeded.is_some())
        {
            return;
        }
        let Some(mind) = self.room.mind(Place::Own) else { return };
        if mind.is_offended() || !is_asked && mind.activity() == Activity::Rest {
            return;
        }
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let is_due = |tale: &&Tale| {
            // One that waits to be asked has nothing against telling the rest at once.
            let is_time = if tale.asked { is_asked } else { tale.at <= clock };
            is_time && !self.known.contains(&(tale.visit_id, tale.kind))
        };
        let Some(tale) = self.tales.iter().filter(is_due).min_by_key(|tale| tale.at) else { return };
        let (told, line) = ((tale.visit_id, tale.kind), lines::tale(tale));
        self.known.push(told);
        // A message is only told when the person turns to it. Until then they know that there is one.
        if told.1 != TaleKind::Message {
            self.told.push(told);
        }
        self.glance(Place::Own, Toward::Person, now, GLANCES);
        self.say(Place::Own, line.into(), false, now);
        self.tells_at = Some(now + if is_asked { TELLS_MORE } else { TELLS_ON });
    }

    /// What the own mascot has told since the last call.
    pub fn told(&mut self) -> Vec<(uuid::Uuid, TaleKind)> {
        std::mem::take(&mut self.told)
    }

    /// One that is attached to the person looks at them now and then, and that is all.
    pub(super) fn glimpse(&mut self, now: Instant) {
        if self.glimpses_at.take_if(|at| now >= *at).is_none() {
            return;
        }
        self.glimpses_at = Some(now + GLIMPSES + Duration::from_secs(40) * (self.gestures % 5) as u32);
        let is_free = self.fondness == Fondness::Close
            && !self.hushed
            && self.heeded.is_none()
            && !self.is_moving()
            && !self.room.is_engaged(Place::Own)
            && self.room.mind(Place::Own).is_some_and(|mind| !mind.is_offended() && mind.activity() != Activity::Rest);
        if is_free {
            self.glance(Place::Own, Toward::Person, now, GLIMPSE);
            if !self.still {
                let motion = self.one_of(Place::Own, &GREETS);
                self.beat(now + FOLLOWS, Place::Own, motion);
            }
        }
    }
}
