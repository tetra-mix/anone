//! How the mascots look from one picture to the next: where they turn to, how their bodies give way, and the signs beside them.

use super::*;

/// A new guest is behind the own mascot at first, looks out, and then takes its place.
/// In logical pixels.
pub(super) const HIDDEN: f64 = 84.0;
/// From when one sleeps until that is shown beside it.
const DEEP: Duration = Duration::from_secs(3);

impl Director {
    /// Whom a mascot looks at right now, if it is someone.
    pub(super) fn regards(&self, place: Place) -> Option<Toward> {
        let member = self.member(place)?;
        let now = self.advanced?;
        if self.heeded.is_some_and(|(heeded, _)| heeded == place) {
            return Some(Toward::Person);
        }
        let engaged = member.engaged.filter(|from| *from <= now).map(|_| Toward::Other);
        member.glances.iter().find(|glance| glance.from <= now).map(|glance| glance.toward).or(engaged)
    }

    /// Which way a mascot looks, in degrees to the right of the picture and down.
    pub fn face(&self, place: Place) -> (f32, f32) {
        // One that sleeps lets its head hang.
        let Some(mind) = self.room.mind(place) else { return if self.dozes(place) { (6.0, 9.0) } else { (0.0, 0.0) } };
        if let Some(trip) = &self.trip {
            return (if trip.goes_right() { AHEAD } else { -AHEAD }, 0.0);
        }
        if let Some(face) = self.air.face() {
            return face;
        }
        let is_heeded = self.heeded.is_some_and(|(heeded, _)| heeded == place);
        if let Some(face) = self.face_of_touch(place) {
            return face;
        }
        if let Some(side) = self.looks_through(place) {
            return (LOOKS_DOWN.0 * side, LOOKS_DOWN.1);
        }
        if mind.is_offended() && !is_heeded {
            return (-AWAY * inward(place), 6.0);
        }
        if self.room.is_cross() && self.regards(place) != Some(Toward::Person) {
            return (-AWAY * inward(place), 2.0);
        }
        if let Some(face) = self.face_of_thing(place).or_else(|| self.face_alone(place)) {
            return face;
        }
        let gaze = self.member(place).map_or((0.0, 0.0), |member| member.gaze.at);
        let strays = |(right, down): (f32, f32)| {
            ((right + gaze.0).clamp(-FARTHEST.0, FARTHEST.0), (down + gaze.1).clamp(-FARTHEST.1, FARTHEST.1))
        };
        match (self.regards(place), mind.activity()) {
            (Some(Toward::Person), _) => (0.0, 0.0),
            (Some(Toward::Up), _) => (0.0, -12.0),
            (Some(Toward::Away), _) => (-AWAY * inward(place), 4.0),
            (Some(Toward::Other), _) => (TALK * inward(place), 0.0),
            (None, Activity::Rest) => (12.0 * mind.side(), 4.0),
            // Never quite to the front, or it would seem to watch the person.
            (None, Activity::Daydream) => strays(((18.0 + 8.0 * mind.side().abs()).copysign(mind.side()), -5.0)),
            (None, Activity::Watch | Activity::Wander | Activity::With(_)) => {
                strays(((18.0 + (WATCH - 18.0) * mind.side().abs()).copysign(mind.side()), 3.0))
            }
            (None, Activity::Beside) => strays((REST * inward(place), 0.0)),
        }
    }

    /// Whether a mascot has its eyes closed.
    pub fn dozes(&self, place: Place) -> bool {
        let stirs = |member: &Member| member.stirs.is_some_and(|until| self.advanced.is_none_or(|now| now < until));
        self.member(place).is_some_and(|member| member.asleep && !stirs(member))
            || self.room.mind(place).is_some_and(|mind| mind.activity() == Activity::Rest && !mind.is_offended())
                && self.regards(place).is_none()
                && !self.is_nodding(place)
                // What they do on the desktop says whether they sleep there.
                && !self.playing.is_on
    }

    /// How far a mascot is to the right of its place and above it, in logical pixels.
    pub fn shift(&self, place: Place, now: Instant) -> (f64, f64) {
        let part = |from: Instant, takes: Duration| {
            (now.saturating_duration_since(from).as_secs_f64() / takes.as_secs_f64()).min(1.0)
        };
        let (trembles, up) = self.member(place).map_or((0.0, 0.0), |member| member.body.shift());
        let out = if place == Place::Own { self.hiding.out } else { 0.0 };
        let near = self.nearer * f64::from(inward(place)) + trembles + out;
        if let Some(trip) = &self.trip {
            return (near + trip.shift(place, now), up);
        }
        let Some(from) = self.steps_out.filter(|_| place == Place::Guest) else { return (near, up) };
        let done = part(from, STEPS_OUT);
        (near + HIDDEN * (1.0 - done * done * (3.0 - 2.0 * done)), up)
    }

    /// Shows a sign for a moment.
    pub(super) fn sign(&mut self, place: Place, sign: Sign, from: Instant, time: Duration) {
        // One that is dizzy has no mind for anything else.
        let is_dizzy = self.advanced.is_some_and(|now| self.is_dizzy(place, now)) && sign != Sign::Dizzy;
        if let Some(member) = self.seat(place).as_mut().filter(|_| !is_dizzy) {
            member.sign = Some(Shown { sign, from, until: from + time });
        }
    }

    /// Moves the bodies on, and the signs beside them.
    pub(super) fn give_way(&mut self, now: Instant) {
        let went = if self.held.is_some() { self.went } else { self.air.went() };
        let (passed, still) = (self.passed, self.still);
        for place in Place::BOTH {
            let (touched, alone) = (self.pose_of_touch(place, now), self.pose_alone(place, now));
            let felt = self.feels(place, now);
            let dozes = self.dozes(place);
            let sign = self.sign_at(place, now);
            let air = self.air.pose(now, self.member(place).map_or(0.0, |member| member.body.flurry()));
            let Some(member) = self.seat(place) else { continue };
            // One whose lids are closed already does not open them to sleep.
            let sleeps = if dozes && member.body.lids() > 0.3 { 1.0 } else { 0.0 };
            let sleeps = Pose { lids: sleeps, ..Pose::default() };
            let pose = touched.with(air).with(alone).with(felt).with(sleeps);
            member.body.advance(&pose, went, passed, still);
            if member.mark.map(|(shown, _)| shown) != sign {
                member.mark = sign.map(|sign| (sign, now));
            }
        }
        self.went = (0.0, 0.0);
    }

    pub(super) fn sign_at(&self, place: Place, now: Instant) -> Option<Sign> {
        let member = self.member(place)?;
        let shown = member.sign.filter(|shown| (shown.from..shown.until).contains(&now)).map(|shown| shown.sign);
        let is_offended = self.room.mind(place).is_some_and(Mind::is_offended);
        shown
            .or_else(|| self.sign_of_touch(place, now))
            .or_else(|| self.air.sign(now, member.body.flurry()))
            .or_else(|| self.sign_alone(place, now))
            .or_else(|| is_offended.then_some(Sign::Anger))
            .or_else(|| self.dozes(place).then_some(Sign::Sleep))
    }

    /// The signs beside the heads.
    pub fn marks(&self, now: Instant) -> Vec<Mark> {
        let mark = |place| {
            let (sign, since) = self.member(place)?.mark?;
            let from = if sign == Sign::Sleep { since + DEEP } else { since };
            let frame = sign.frame(now.checked_duration_since(from)?);
            let frame = if self.still { sign.still() } else { frame };
            let (right, up) = self.shift(place, now);
            // It follows by steps, because it is painted anew each time.
            let step = |far: f64| (far / 4.0).round() as i32 * 4;
            Some(Mark { place, sign, frame, shift: (step(right), step(up)) })
        };
        Place::BOTH.into_iter().filter_map(mark).collect()
    }

    /// How a body gives way to what is done to it.
    pub fn body(&self, place: Place) -> Body {
        self.member(place).map_or_else(Body::default, |member| member.body)
    }

    /// Whether the person carries them, or they fall or leap.
    pub fn is_off_the_ground(&self) -> bool {
        self.is_held() || self.air.is_up()
    }

    /// Whether a mascot does something of its own while nothing is asked of it. That would go against what it shows.
    pub fn is_at_ease(&self, place: Place) -> bool {
        self.held.as_ref().is_none_or(|held| held.place != place)
            && self.member(place).is_none_or(|member| member.petted.is_none() && !self.is_nodding(place))
            && self.room.mind(place).is_none_or(|mind| !mind.is_offended())
            && self.show_of(place).is_none()
            && !self.room.is_cross()
    }

    /// Whether a body swings, falls or trembles.
    pub fn gives_way(&self) -> bool {
        self.held.is_some()
            || self.is_ball_up()
            || Place::BOTH.iter().any(|place| self.member(*place).is_some_and(|m| m.body.moves()))
    }

    /// Whether something is moving that needs more pictures than breathing does.
    pub fn is_busy(&self, now: Instant) -> bool {
        self.trip.is_some()
            || self.beats.first().is_some_and(|(at, ..)| *at <= now + ms(100))
            || self.last_beat.is_some_and(|at| now < at + MOVES)
    }
}
