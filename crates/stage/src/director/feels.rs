//! What is to be seen of how a mascot feels, beside what its hands and head do.

use super::*;
use crate::marks::Idea;

/// How far one is blown up that is offended.
const PUFFED: f64 = 0.7;
/// How long it stretches when it has slept.
pub(super) const STRETCHES: Duration = ms(1700);
/// How long it thinks of something.
const THINKS: Duration = ms(6000);

/// A pose for a moment, whatever the mascot does.
#[derive(Clone, Copy)]
pub(super) struct Posed {
    pose: Pose,
    from: Instant,
    until: Instant,
}

impl Director {
    /// Has it look like that for a while, on top of what it does.
    pub(super) fn poses(&mut self, place: Place, pose: Pose, from: Instant, takes: Duration) {
        if let Some(member) = self.seat(place) {
            member.posed = Some(Posed { pose, from, until: from + takes });
        }
    }

    pub(super) fn thinks(&mut self, place: Place, now: Instant) {
        let Some(member) = self.seat(place) else { return };
        let idea = Idea::ALL[member.dice.up_to(Idea::ALL.len() as f32) as usize % Idea::ALL.len()];
        self.sign(place, Sign::Thought(idea), now + ms(1200), THINKS);
    }

    /// It has just begun something else than to rest.
    pub(super) fn wakes_up(&mut self, place: Place, now: Instant) {
        let yawns = Pose { stretch: 1.2, face: Some(Face::Yawn), ..Pose::default() };
        self.poses(place, yawns, now, STRETCHES);
    }

    pub(super) fn feels(&self, place: Place, now: Instant) -> Pose {
        let Some(member) = self.member(place) else { return Pose::default() };
        let posed = member.posed.filter(|posed| (posed.from..posed.until).contains(&now)).map(|posed| posed.pose);
        let mut pose = posed.unwrap_or_default();
        if self.room.mind(place).is_some_and(Mind::is_offended) {
            pose = pose.with(Pose { face: Some(Face::Pout), puff: PUFFED, ..Pose::default() });
        }
        let face = match member.sign.filter(|shown| (shown.from..shown.until).contains(&now)).map(|shown| shown.sign) {
            Some(Sign::Thought(Idea::RiceBall | Idea::Cake | Idea::Gift | Idea::Star)) => Some(Face::Sparkle),
            _ if self.room.is_cross() && self.held.is_none() => Some(Face::Pout),
            _ => None,
        };
        pose.with(Pose { face, ..Pose::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{Play, find},
        *,
    };
    use Place::Own;

    fn shows(play: &Play, face: Face) -> bool {
        Face::ALL.into_iter().zip(play.director.body(Own).faces()).any(|(f, weight)| f == face && weight > 0.8)
    }

    #[test]
    fn one_that_rests_yawns_first_and_stretches_when_it_has_slept() {
        let mut play = find(Play::alone, |play| play.director.is_nodding(Own));
        play.goes_on(900);
        assert!(shows(&play, Face::Yawn));
        while !play.director.dozes(Own) {
            play.step();
        }
        play.goes_on(2000);
        while play.director.dozes(Own) {
            play.step();
        }
        play.goes_on(900);
        assert!(shows(&play, Face::Yawn) && play.director.body(Own).stretch() > 1.1);
        play.goes_on(3000);
        assert!(play.director.body(Own).stretch() < 1.05);
    }

    #[test]
    fn it_thinks_of_something_and_forgets_it() {
        let thinks = |play: &Play| matches!(play.director.marks(play.now())[..], [Mark { sign: Sign::Thought(_), .. }]);
        let mut play = find(Play::alone, thinks);
        play.goes_on(7000);
        assert!(!thinks(&play));
    }
}
