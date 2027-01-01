//! Lets mascots live for hours in a moment, and looks at what they did.

use anone_behavior::*;
use anone_core::{
    Place::{self, Guest, Own},
    types::{Bond, Deed, Errand, ErrandEnd, ErrandKind, Fondness, Habit, Mood, Nature, Pastime, Shifts},
};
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
        room.set(Own, Some((Uuid::from_u128(mascot * 7919), &Nature::default())));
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
        day.room.set(Guest, Some((Uuid::from_u128(mascot * 104_729), &Nature::default())));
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
                Act::Plays(..) => self.moving_until = self.at + seconds(8),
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
        assert!((1..=36).contains(&walks), "mascot {mascot} walked {walks} times");
        let muttered: Vec<_> =
            day.acts.iter().filter(|(_, act)| matches!(act, Act::Mutters(..))).map(|(at, _)| *at).collect();
        assert!(muttered.windows(2).all(|two| two[1] - two[0] >= seconds(595)), "{muttered:?}");
        assert!(muttered.windows(3).all(|three| three[2] - three[0] >= seconds(3595)), "{muttered:?}");
    }
}

#[test]
fn two_talk_and_play_all_the_time_with_a_breath_between() {
    let mut talks = 0;
    let mut plays = 0;
    for mascot in 1..=MANY {
        let mut day = Day::pair(mascot);
        day.until(seconds(30 * 60));
        let openings = day.openings();
        assert!(openings.windows(2).all(|two| two[1] - two[0] >= seconds(10)), "{openings:?}");
        assert!(day.count(|act| matches!(act, Act::Says(_, _, 6..))) == 0);
        let rests = day.count(|act| matches!(act, Act::Begins(_, Activity::Rest)));
        assert!(rests <= 4, "mascot {mascot} rests {rests} times");
        talks += openings.len();
        plays += day.count(|act| matches!(act, Act::Plays(..)));
    }
    let (talks, plays) = (talks as f64 / MANY as f64, plays as f64 / MANY as f64);
    assert!((18.0..32.0).contains(&talks) && (5.0..12.0).contains(&plays), "talks {talks}, plays {plays}");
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
    day.acts.clear();
    day.until(day.at + seconds(10));
    assert_eq!(day.count(|act| matches!(act, Act::Says(_, _, 1))), 1);
}

#[test]
fn a_talk_ends_when_one_leaves_or_another_comes() {
    for next in [None, Some(Uuid::from_u128(5))] {
        let mut day = talking();
        day.acts.clear();
        let nature = Nature::default();
        assert!(day.room.set(Guest, next.map(|mascot| (mascot, &nature))));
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
    let after = day.room.mind(Own).unwrap().drives;
    assert!((after.energy - before.energy).abs() < 0.5, "one step at most: {before:?} {after:?}");
}

#[test]
fn with_reduced_motion_nobody_walks_or_plays() {
    for mascot in 1..=10 {
        for mut day in [Day::alone(mascot), Day::pair(mascot)] {
            day.around.is_still = true;
            day.until(seconds(3600));
            let moves = |act: &Act| matches!(act, Act::Begins(_, Activity::Wander) | Act::Invites(..) | Act::Plays(..));
            assert_eq!(day.count(moves), 0);
        }
    }
}

#[test]
fn only_those_who_do_not_like_it_have_enough_of_being_touched() {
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
        patience.push((affinity as u32, liked));
        if liked == 100 {
            continue;
        }
        // To go on with it does not make it turn away for longer.
        for _ in 0..3 {
            day.until(day.at + seconds(5));
            assert!(day.room.mind(Own).unwrap().is_offended());
            assert_eq!(feels(&mut day), Feeling::Dislikes);
        }
        day.until(day.at + seconds(35));
        assert!(!day.room.mind(Own).unwrap().is_offended());
        day.until(day.at + seconds(600));
        assert_ne!(feels(&mut day), Feeling::Dislikes, "it does not stay angry");
    }
    patience.sort();
    let averse = patience.iter().filter(|(_, liked)| *liked < 100).count();
    assert!(patience.is_sorted_by_key(|(_, liked)| *liked == 100), "{patience:?}");
    assert!((1..patience.len() / 3).contains(&averse), "{averse}");
}

#[test]
fn they_look_at_the_pointer_when_they_feel_like_it() {
    for mascot in 1..=MANY {
        let mut day = Day::alone(mascot);
        day.step();
        let first = (0..20).filter(|_| day.room.notices(Own, true)).count();
        assert!((1..8).contains(&first), "{first}: neither never nor each time");
    }
}

#[test]
fn one_that_is_lulled_sleeps() {
    let mut day = Day::alone(1);
    day.step();
    day.room.lull(Own);
    assert_eq!(day.room.mind(Own).unwrap().activity(), Activity::Rest);
    assert!((0..100).all(|_| !day.room.notices(Own, true)), "and sees nothing");
}

/// Mascots that have changed as much as they can, each in something else.
fn extreme(shift: i8) -> impl Iterator<Item = Day> {
    let shifts = [
        Shifts { extraversion: shift, ..Shifts::default() },
        Shifts { openness: shift, ..Shifts::default() },
        Shifts { agreeableness: shift, neuroticism: -shift, ..Shifts::default() },
        Shifts { conscientiousness: shift, ..Shifts::default() },
    ];
    (1..=MANY).map(move |mascot| {
        let mut day = Day::alone(mascot);
        day.room.set(Own, None);
        let nature = Nature { shifts: shifts[mascot as usize % shifts.len()], ..Nature::default() };
        day.room.set(Own, Some((Uuid::from_u128(mascot * 7919), &nature)));
        day
    })
}

#[test]
fn nobody_changes_so_much_that_their_days_fall_apart() {
    for mut day in extreme(15).chain(extreme(-15)) {
        let mut rests = 0;
        for _ in 0..8 * 3600 {
            day.step();
            rests += usize::from(day.room.mind(Own).unwrap().activity() == Activity::Rest);
        }
        let traits = day.room.mind(Own).unwrap().traits;
        assert!((2880..=17_280).contains(&rests), "rests {rests} s: {traits:?}");
        assert!(day.count(|act| matches!(act, Act::Begins(_, Activity::Wander))) <= 36, "{traits:?}");
    }
}

#[test]
fn a_nature_that_changes_disturbs_nothing() {
    let mut day = Day::alone(1);
    day.until(seconds(900));
    let (drives, activity) = (day.room.mind(Own).unwrap().drives, day.room.mind(Own).unwrap().activity());
    let nature = Nature { habits: vec![Habit::LookUp], ..Nature::default() };
    assert!(!day.room.set(Own, Some((Uuid::from_u128(7919), &nature))));
    let mind = day.room.mind(Own).unwrap();
    assert!(mind.has(Habit::LookUp));
    assert_eq!((mind.drives, mind.activity()), (drives, activity));
}

#[test]
fn some_walk_before_they_rest_and_some_are_slow_to_wake() {
    let (mut walkers, mut sleepers) = (0, 0);
    for mascot in 1..=MANY {
        let mut day = Day::alone(mascot);
        day.until(seconds(8 * 3600));
        let mind = day.room.mind(Own).unwrap();
        let (walks, sleeps) = (mind.has(Habit::WalkBeforeBed), mind.has(Habit::SlowToWake));
        let begun = |act: &Act| match act {
            Act::Begins(_, activity) => Some(*activity),
            _ => None,
        };
        let begun: Vec<_> = day.acts.iter().filter_map(|(_, act)| begun(act)).collect();
        let to_bed = begun.windows(2).filter(|two| *two == [Activity::Wander, Activity::Rest]).count();
        assert!(walks || to_bed == 0, "a walk ends with a look around");
        walkers += usize::from(walks && to_bed > 0);
        if sleeps {
            sleepers += 1;
            assert!(begun.windows(2).all(|two| two[0] != Activity::Rest || two[1] == Activity::Daydream), "{begun:?}");
        }
    }
    assert!(walkers > 0 && sleepers > 0, "{walkers} walk, {sleepers} are slow");
}

#[test]
fn friends_are_together_more_than_those_who_do_not_get_along() {
    let together = |bond| {
        let (mut beside, mut talks, mut plays) = (0, 0, 0);
        for mascot in 1..=MANY {
            let mut day = Day::pair(mascot);
            day.room.set_ties(bond, Fondness::Plain);
            for _ in 0..1800 {
                day.step();
                beside += usize::from(day.room.mind(Own).unwrap().activity() == Activity::Beside);
            }
            talks += day.openings().len();
            plays += day.count(|act| matches!(act, Act::Plays(..)));
        }
        [beside, talks + plays, plays]
    };
    let [close, plain, distant] = [Bond::Close, Bond::Plain, Bond::Distant].map(together);
    for i in 0..3 {
        assert!(close[i] > plain[i] && plain[i] > distant[i], "{close:?} {plain:?} {distant:?}");
    }
    assert!(distant[1] > 0, "they still talk");
}

#[test]
fn a_quarrel_is_rare_and_ends_the_talking_for_this_visit() {
    let quarrel = |act: &Act| matches!(act, Act::Says(_, Subject::Topic(Topic::Quarrel { .. }), 0));
    let mut quarrels = 0;
    for mascot in 1..=400 {
        let mut day = Day::pair(mascot);
        day.room.set_ties(Bond::Distant, Fondness::Plain);
        day.until(seconds(3600));
        let Some(at) = day.acts.iter().find(|(_, act)| quarrel(act)).map(|(at, _)| *at) else {
            assert!(!day.room.is_cross());
            continue;
        };
        quarrels += 1;
        // It may just have begun.
        day.until(seconds(3620));
        assert!(day.room.is_cross());
        let after = day.acts.iter().filter(|(when, _)| *when > at + seconds(15)).map(|(_, act)| act);
        let is_together =
            |act: &&Act| matches!(act, Act::Says(..) | Act::Invites(..) | Act::Begins(_, Activity::Beside));
        let after: Vec<_> = after.filter(is_together).collect();
        assert!(after.is_empty(), "{at:?} {after:?}");
        let deeds = day.room.deeds();
        assert_eq!(deeds.iter().filter(|(_, deed)| *deed == Deed::Quarrel).count(), 2, "it is one for both");
        // The next guest has nothing to do with it.
        day.room.set(Guest, Some((Uuid::from_u128(5), &Nature::default())));
        assert!(!day.room.is_cross());
    }
    assert!((4..80).contains(&quarrels), "{quarrels} of 400 in an hour");
}

#[test]
fn a_guest_sees_once_that_someone_sleeps_or_works() {
    let mut day = Day::pair(1);
    day.around.is_hushed = true;
    day.until(seconds(4 * 60));
    assert!(day.room.deeds().iter().all(|(_, deed)| *deed != Deed::Busy), "not for a moment");
    day.until(seconds(3 * 3600));
    let guest = Uuid::from_u128(104_729);
    let mut seen: Vec<_> = day.room.deeds();
    seen.retain(|(_, deed)| matches!(deed, Deed::Busy | Deed::Nap));
    seen.sort_by_key(|(_, deed)| *deed == Deed::Nap);
    assert_eq!(seen, [(guest, Deed::Busy), (guest, Deed::Nap)]);
}

#[test]
#[ignore = "prints numbers for the documents"]
fn numbers() {
    let mut shares = [0usize; 4];
    let mut paired = [0usize; 4];
    let (mut walks, mut talks, mut lines, mut plays) = (0, 0, 0, 0);
    let kind = |day: &Day| match day.room.mind(Own).unwrap().activity() {
        Activity::Rest => 0,
        Activity::Daydream => 1,
        Activity::With(_) => 2,
        _ => 3,
    };
    for mascot in 1..=MANY {
        let mut day = Day::alone(mascot);
        for _ in 0..8 * 3600 {
            day.step();
            shares[kind(&day)] += 1;
        }
        walks += day.count(|act| matches!(act, Act::Begins(_, Activity::Wander)));
        let mut pair = Day::pair(mascot);
        for _ in 0..1800 {
            pair.step();
            paired[kind(&pair)] += 1;
        }
        lines += pair.count(|act| matches!(act, Act::Says(..)));
        talks += pair.openings().len();
        plays += pair.count(|act| matches!(act, Act::Plays(..)));
    }
    let many = MANY as f64;
    println!("rest, dream, things, else {:?}", shares.map(|s| s as f64 / many / 28_800.0));
    println!("and with a friend {:?}", paired.map(|s| s as f64 / many / 1800.0));
    println!("lines {}", lines as f64 / many);
    println!(
        "walks in 8 h {}, talks {} and plays {} in 30 min",
        walks as f64 / many,
        talks as f64 / many,
        plays as f64 / many
    );
}

/// The system may call late while nothing is to be seen.
#[test]
fn they_live_on_when_they_are_called_late() {
    let mut late = 0;
    let mut very_late = 0;
    for mascot in 1..=MANY {
        for (frame, talks) in [(8, &mut late), (30, &mut very_late)] {
            let mut day = Day::pair(mascot);
            day.frame = seconds(frame);
            day.until(seconds(3600));
            *talks += day.count(|act| matches!(act, Act::Says(_, _, 0)));
        }
    }
    assert!(late > 0 && very_late > 0, "{late}, {very_late}");
}

fn errand(kind: ErrandKind, with: Option<u128>) -> Errand {
    Errand { id: Uuid::from_u128(5), kind, with: with.map(Uuid::from_u128), for_ms: 0 }
}

impl Day {
    /// Until it has done what it has in mind, or could not. The errand is still there after that.
    fn runs(&mut self, place: Place, errand: Errand, minutes: u64) -> Vec<ErrandEnd> {
        let mut ends = Vec::new();
        let end = self.at + seconds(60 * minutes);
        while self.at < end {
            self.room.set_errand(place, Some(errand));
            self.step();
            ends.extend(self.room.errands_done().into_iter().map(|(_, done)| done.how));
        }
        ends
    }
}

#[test]
fn it_does_what_it_has_in_mind_once() {
    for mascot in 1..=MANY {
        let mut day = Day::alone(mascot);
        assert_eq!(day.runs(Own, errand(ErrandKind::Rest, None), 1), [ErrandEnd::Done]);
        let mut day = Day::alone(mascot);
        assert_eq!(day.runs(Own, errand(ErrandKind::Explore, None), 6), [ErrandEnd::Done]);
        assert!(day.count(|act| matches!(act, Act::Begins(_, Activity::Wander))) > 0, "mascot {mascot}");
        assert!(day.at >= seconds(300), "no sooner than it may walk");
        let mut day = Day::alone(mascot);
        day.around.roams = None;
        assert_eq!(day.runs(Own, errand(ErrandKind::Explore, None), 1), [ErrandEnd::Done]);
        assert_eq!(day.count(|act| matches!(act, Act::Begins(_, Activity::Wander))), 0);
    }
}

#[test]
fn whoever_it_has_in_mind_may_not_want_to() {
    let mut ends = [0; 2];
    for mascot in 1..=MANY {
        for kind in [ErrandKind::Play, ErrandKind::Talk] {
            let mut day = Day::pair(mascot);
            let ran = day.runs(Own, errand(kind, Some(mascot * 104_729)), 5);
            assert!(ran.len() == 1, "mascot {mascot}: {ran:?}");
            ends[usize::from(ran[0] == ErrandEnd::Declined)] += 1;
            assert_eq!(Day::pair(mascot).runs(Own, errand(kind, Some(3)), 5), [], "that one is not here");
            assert_eq!(Day::alone(mascot).runs(Own, errand(kind, Some(3)), 5), []);
        }
    }
    assert!(ends.iter().all(|count| *count > 5), "{ends:?}");
}

#[test]
fn it_does_more_of_what_it_is_taken_with() {
    let times = |what, into: &[Pastime]| -> usize {
        let count = |mascot| {
            let mut day = Day::alone(mascot);
            day.room
                .set(Own, Some((Uuid::from_u128(mascot * 7919), &Nature { into: into.to_vec(), ..Nature::default() })));
            day.until(seconds(4 * 3600));
            day.room.deeds().iter().filter(|(_, deed)| *deed == Deed::Fun(what)).count()
        };
        (1..=MANY).map(count).sum()
    };
    for what in [Pastime::Ball, Pastime::Book, Pastime::Computer, Pastime::Magnifier, Pastime::Walk, Pastime::Watch] {
        let (before, after) = (times(what, &[]), times(what, &[what]));
        println!("{what:?}: {before} and {after}");
        assert!(before > 0 && after * 10 > before * 13, "{what:?}: {before} and {after}");
    }
}

#[test]
fn nobody_plays_with_what_is_not_there() {
    for mut day in (1..=MANY).flat_map(|mascot| [Day::alone(mascot), Day::pair(mascot)]) {
        day.around.without = Without { book: true, magnifier: true };
        day.until(seconds(4 * 3600));
        let missing = |act: &Act| {
            matches!(
                act,
                Act::Begins(_, Activity::With(Thing::Book | Thing::Magnifier))
                    | Act::Plays(_, Game::With(Thing::Book | Thing::Magnifier))
            )
        };
        assert_eq!(day.count(missing), 0);
    }
}

#[test]
fn at_work_it_does_what_it_has_in_mind_but_talks_later() {
    for mascot in 1..=MANY {
        let mut day = Day::pair(mascot);
        day.around.is_hushed = true;
        assert_eq!(day.runs(Own, errand(ErrandKind::Talk, Some(mascot * 104_729)), 5), []);
        let mut day = Day::alone(mascot);
        day.around.is_hushed = true;
        assert_eq!(day.runs(Own, errand(ErrandKind::Explore, None), 10), [ErrandEnd::Done]);
    }
}

#[test]
fn it_is_still_tired_when_it_comes_home() {
    let tired = Mood { energy: 12, curiosity: 50, company: 40, space: 0 };
    let mut day = Day::alone(1);
    day.room.recalls(Own, tired);
    day.room.comes_home(Own);
    assert_eq!(day.room.mind(Own).unwrap().drives.energy, 12.0, "it is known how tired it is");
    assert_eq!(day.until(seconds(50)).room.moods(), []);
    let moods = day.until(seconds(70)).room.moods();
    assert_eq!(moods.len(), 1);
    assert!(moods[0].1.energy <= 16, "{moods:?}");
    assert_eq!(day.room.moods(), []);
    let mut day = Day::alone(1);
    day.room.comes_home(Own);
    assert_eq!(day.room.mind(Own).unwrap().drives.energy, 35.0);
}
