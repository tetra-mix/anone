//! Lets mascots live for hours in a moment, and looks at what they did.

use anone_behavior::*;
use anone_core::Place::{self, Guest, Own};
use std::time::{Duration, Instant};
use uuid::Uuid;

const MANY: u128 = 60;

const fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

/// A stage without a picture: lines take three seconds, a walk five and a game eight.
struct Day {
    room: Room,
    start: Instant,
    at: Duration,
    frame: Duration,
    around: Around,
    loud_until: Duration,
    moving_until: Duration,
    acts: Vec<(Duration, Act)>,
}

impl Day {
    fn alone(mascot: u128) -> Self {
        let mut room = Room::default();
        room.set(Own, Some(Uuid::from_u128(mascot * 7919)));
        let around = Around { roams: Some(seconds(300)), ..Around::default() };
        Self {
            room,
            start: Instant::now(),
            at: Duration::ZERO,
            frame: seconds(1),
            around,
            loud_until: Duration::ZERO,
            moving_until: Duration::ZERO,
            acts: Vec::new(),
        }
    }

    fn pair(mascot: u128) -> Self {
        let mut day = Self::alone(mascot);
        day.room.set(Guest, Some(Uuid::from_u128(mascot * 104_729)));
        day
    }

    fn step(&mut self) {
        self.around.is_loud = self.at < self.loud_until;
        self.around.is_moving = self.at < self.moving_until;
        for act in self.room.advance(self.start + self.at, self.around) {
            match act {
                Act::Begins(_, Activity::Wander) => {
                    self.around.is_away = !self.around.is_away;
                    self.moving_until = self.at + seconds(5);
                }
                Act::Hop(_) | Act::Chase(_) => self.moving_until = self.at + seconds(8),
                Act::Says(_, _, said) => {
                    self.around.has_answer = said < 1;
                    self.loud_until = self.at + seconds(3);
                }
                Act::Mutters(..) | Act::Answers(..) => self.loud_until = self.at + seconds(3),
                _ => {}
            }
            self.acts.push((self.at, act));
        }
        self.at += self.frame;
    }

    fn until(&mut self, end: Duration) -> &mut Self {
        while self.at < end {
            self.step();
        }
        self
    }

    fn count(&self, what: impl Fn(&Act) -> bool) -> usize {
        self.acts.iter().filter(|(_, act)| what(act)).count()
    }

    /// When a talk begins.
    fn openings(&self) -> Vec<Duration> {
        self.acts.iter().filter(|(_, act)| matches!(act, Act::Says(_, _, 0))).map(|(at, _)| *at).collect()
    }

    fn answers(&self) -> Vec<Place> {
        let places = self.acts.iter().filter_map(|(_, act)| match act {
            Act::Answers(place, ..) => Some(*place),
            _ => None,
        });
        places.collect()
    }
}

#[test]
fn a_day_alone_has_a_bit_of_everything() {
    for mascot in 1..=MANY {
        let mut day = Day::alone(mascot);
        let mut spent = [0u32; 3];
        for _ in 0..8 * 3600 {
            day.step();
            match day.room.mind(Own).unwrap().activity() {
                Activity::Rest => spent[0] += 1,
                Activity::Daydream => spent[1] += 1,
                _ => spent[2] += 1,
            }
        }
        let shares = spent.map(|seconds| f64::from(seconds) / (8.0 * 3600.0));
        assert!(shares.iter().all(|share| (0.1..0.6).contains(share)), "mascot {mascot}: {shares:?}");
        let walks = day.count(|act| matches!(act, Act::Begins(_, Activity::Wander)));
        assert!((1..=30).contains(&walks), "mascot {mascot} walked {walks} times");
        let muttered: Vec<_> =
            day.acts.iter().filter(|(_, act)| matches!(act, Act::Mutters(..))).map(|(at, _)| *at).collect();
        assert!(muttered.windows(2).all(|two| two[1] - two[0] >= seconds(595)), "{muttered:?}");
        assert!(muttered.windows(3).all(|three| three[2] - three[0] >= seconds(3595)), "{muttered:?}");
    }
}

#[test]
fn two_talk_and_play_now_and_then_and_never_have_to() {
    let mut talks = 0;
    let mut plays = 0;
    for mascot in 1..=MANY {
        let mut day = Day::pair(mascot);
        day.until(seconds(30 * 60));
        let openings = day.openings();
        assert!(openings.windows(2).all(|two| two[1] - two[0] >= seconds(60)), "{openings:?}");
        assert!(day.count(|act| matches!(act, Act::Says(_, _, 4..))) == 0);
        talks += openings.len();
        plays += day.count(|act| matches!(act, Act::Hop(_) | Act::Chase(_)));
    }
    let (talks, plays) = (talks as f64 / MANY as f64, plays as f64 / MANY as f64);
    assert!((2.0..8.0).contains(&talks) && (0.5..5.0).contains(&plays), "talks {talks}, plays {plays}");
}

#[test]
fn the_rate_of_pictures_decides_nothing() {
    for mascot in 1..=10 {
        let run = |frame| {
            let mut day = Day::pair(mascot);
            day.frame = Duration::from_millis(frame);
            day.until(seconds(20 * 60));
            day.acts.into_iter().map(|(_, act)| act).collect::<Vec<_>>()
        };
        // These fit into the seconds that a line takes, so that everything ends at the same time.
        assert_eq!(run(100), run(50), "mascot {mascot}");
    }
}

#[test]
fn a_friend_may_answer_a_person_or_leave_it() {
    let mut seen = [false; 3];
    for mascot in 1..=MANY {
        let mut day = Day::pair(mascot);
        day.until(seconds(300));
        day.acts.clear();
        day.room.hear(Heard { named: None, is_question: true });
        day.until(seconds(315));
        let answers = day.answers();
        assert!(answers.len() < 2 || answers[0] != answers[1], "each answers once");
        seen[answers.len()] = true;
        // Nobody waits for ever, whatever came of it.
        day.until(seconds(3600));
        assert!(!day.openings().is_empty(), "mascot {mascot}");
    }
    assert_eq!(seen, [true; 3], "none, one, both");
}

#[test]
fn its_name_makes_an_answer_likely() {
    let answered = |named| {
        let days = (1..=MANY).filter(|mascot| {
            let mut day = Day::pair(*mascot);
            day.until(seconds(60)).room.hear(Heard { named, is_question: false });
            day.until(seconds(75)).answers().contains(&Guest)
        });
        days.count()
    };
    assert!(answered(Some(Guest)) > answered(Some(Own)));
}

/// Goes on until someone has begun to talk, and the other one is about to answer.
fn talking() -> Day {
    for mascot in 1.. {
        let mut day = Day::pair(mascot);
        while day.at < seconds(1800) {
            day.step();
            if matches!(day.acts.last(), Some((_, Act::Says(_, _, 0)))) {
                let Some((_, Act::Says(speaker, ..))) = day.acts.last().copied() else { unreachable!() };
                let listener = if speaker == Own { Guest } else { Own };
                if day.room.is_engaged(listener) && !matches!(day.acts.last(), Some((_, Act::Nods(_)))) {
                    return day;
                }
            }
        }
    }
    unreachable!()
}

#[test]
fn a_talk_goes_on_when_the_person_turns_to_the_one_who_spoke() {
    let mut day = talking();
    let Some((_, Act::Says(speaker, ..))) = day.acts.last().copied() else { unreachable!() };
    day.around.heeded = Some(speaker);
    day.until(day.at + seconds(10));
    assert_eq!(day.count(|act| matches!(act, Act::Says(_, _, 1))), day.openings().len());
}

#[test]
fn a_talk_ends_when_one_leaves_or_another_comes() {
    for next in [None, Some(Uuid::from_u128(5))] {
        let mut day = talking();
        day.acts.clear();
        assert!(day.room.set(Guest, next));
        assert!(!day.room.is_engaged(Own));
        day.until(day.at + seconds(20));
        assert_eq!(day.count(|act| matches!(act, Act::Says(_, _, 1..))), 0);
    }
}

#[test]
fn nothing_is_caught_up_with_after_a_sleep() {
    let mut day = talking();
    let before = day.room.mind(Own).unwrap().drives;
    day.at += seconds(8 * 3600);
    day.acts.clear();
    day.loud_until = Duration::ZERO;
    day.step();
    assert!(day.acts.is_empty());
    assert_eq!(day.room.mind(Own).unwrap().drives, before);
}

#[test]
fn with_reduced_motion_nobody_walks_or_plays() {
    for mascot in 1..=10 {
        for mut day in [Day::alone(mascot), Day::pair(mascot)] {
            day.around.is_still = true;
            day.until(seconds(3600));
            let moves = |act: &Act| {
                matches!(act, Act::Begins(_, Activity::Wander) | Act::Invites(_) | Act::Hop(_) | Act::Chase(_))
            };
            assert_eq!(day.count(moves), 0);
        }
    }
}

#[test]
fn everyone_has_enough_of_being_touched_at_some_point() {
    let mut patience = Vec::new();
    for mascot in 1..=MANY {
        let mut day = Day::alone(mascot);
        day.step();
        let affinity = day.room.mind(Own).unwrap().traits.touch_affinity;
        let feels = |day: &mut Day| match day.room.touch(Own, Touch::Stroke) {
            Some(Act::Feels(_, _, feeling)) => feeling,
            other => panic!("{other:?}"),
        };
        let liked = (0..100).take_while(|_| feels(&mut day) != Feeling::Dislikes).count();
        assert!((1..30).contains(&liked), "{liked}");
        patience.push((affinity as u32, liked));
        // To go on with it does not make it turn away for longer.
        for _ in 0..5 {
            day.until(day.at + seconds(5));
            assert!(day.room.mind(Own).unwrap().is_offended());
            assert_eq!(feels(&mut day), Feeling::Dislikes);
        }
        day.until(day.at + seconds(10));
        assert!(!day.room.mind(Own).unwrap().is_offended());
        day.until(day.at + seconds(600));
        assert_ne!(feels(&mut day), Feeling::Dislikes, "it does not stay angry");
    }
    patience.sort();
    assert!(patience.first().unwrap().1 < patience.last().unwrap().1);
}
