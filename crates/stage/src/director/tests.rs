use super::*;
use anone_behavior::Subject;
use anone_core::{Actor, Cue, types::Bond};
use uuid::Uuid;

pub(super) struct Play {
    pub director: Director,
    pub scene: Scene,
    pub heed: Option<Heed>,
    pub still: bool,
    pub near: bool,
    pub x: f64,
    pub home: f64,
    pub start: Instant,
    pub at: Duration,
    /// From one call to the next.
    pub frame: Duration,
    heard: Vec<(Place, &'static str)>,
}

/// Of a motion, or of what it feels.
fn name(gesture: Gesture) -> &'static str {
    match gesture {
        Gesture::Plays(motion) => motion,
        Gesture::Reacts(reaction, _) => format!("{reaction:?}").leak(),
    }
}

fn actor(place: Place, mascot: u128, entrance: Option<Entrance>) -> Actor {
    Actor {
        mascot_id: Uuid::from_u128(mascot),
        place,
        name: "ミモ".into(),
        look: None,
        nature: Default::default(),
        owner_name: None,
        leaves_at: None,
        bond: Default::default(),
        fondness: Default::default(),
        loose: false,
        thinking: false,
        asleep: false,
        mood: None,
        errand: None,
        says: None,
        cue: entrance.map(|entrance| Cue { id: 1, entrance }),
    }
}

impl Play {
    /// At the right end of a wide screen. The window goes along with the mascots.
    pub fn new(actors: Vec<Actor>) -> Self {
        Self {
            director: Director::default(),
            scene: Scene { actors, ..Scene::default() },
            heed: None,
            still: false,
            near: false,
            x: 1000.0,
            home: 1000.0,
            start: Instant::now(),
            at: ms(0),
            frame: ms(50),
            heard: Vec::new(),
        }
    }

    pub fn alone(mascot: u128) -> Self {
        Self::new(vec![actor(Own, mascot, None)])
    }

    pub fn pair(mascot: u128, entrance: Option<Entrance>) -> Self {
        Self::new(vec![actor(Own, mascot, None), actor(Guest, mascot + 1000, entrance)])
    }

    pub fn now(&self) -> Instant {
        self.start + self.at
    }

    /// Goes on by one picture, and returns the names of what is played and felt.
    pub fn step(&mut self) -> Vec<(Place, &'static str)> {
        let now = self.now();
        let ground = Ground { x: self.x, min: 500.0, max: 1000.0, home: self.home, ends: (0.0, 1000.0) };
        self.director.set(&self.scene, self.heed, None, self.still, now);
        self.director.set_ground(Roams::Often, Some(ground), self.near);
        let plays = self.director.advance(now).into_iter().map(|(place, gesture)| (place, name(gesture))).collect();
        self.x = self.director.x(now).unwrap_or(self.x);
        if let Some((place, line)) = self.director.line()
            && self.heard.last().is_none_or(|last| *last != (place, &*line))
        {
            self.heard.push((place, line.into_owned().leak()));
        }
        self.at += self.frame;
        plays
    }

    /// Goes on for so many milliseconds, and returns what was played.
    pub fn goes_on(&mut self, time: u64) -> Vec<(Place, &'static str)> {
        let end = self.at + ms(time);
        let mut plays = Vec::new();
        while self.at < end {
            plays.extend(self.step());
        }
        plays
    }

    /// Goes on until something is so, for an hour at most.
    pub fn waits_for(&mut self, what: impl Fn(&Self) -> bool) -> bool {
        let end = self.at + Duration::from_secs(3600);
        while self.at < end {
            self.step();
            if what(self) {
                return true;
            }
        }
        false
    }

    pub fn heeds(&mut self, place: Place) {
        let mascot = self.scene.actors.iter().find(|a| a.place == place).unwrap().mascot_id;
        self.heed = Some(Heed { mascot, at: self.now() });
    }

    pub fn yaw(&self, place: Place) -> f32 {
        self.director.face(place).0
    }
}

/// Someone for whom it comes to that. Not everyone does everything.
pub(super) fn find(make: impl Fn(u128) -> Play, what: impl Fn(&Play) -> bool + Copy) -> Play {
    (1..100)
        .find_map(|mascot| {
            let mut play = make(mascot);
            play.waits_for(what).then_some(play)
        })
        .expect("nobody does it")
}

use Place::{Guest, Own};

#[test]
fn a_new_guest_steps_out_and_the_host_looks_around() {
    let mut play = Play::pair(1, Some(Entrance::FirstVisit));
    assert_eq!(play.goes_on(100), [(Guest, "Peek")]);
    assert_eq!(play.director.shift(Guest, play.now()).0, shows::HIDDEN);
    assert_eq!(play.goes_on(2000)[0], (Own, "LookAround"));
    assert_eq!(
        (play.director.shift(Guest, play.now()), play.director.shift(Own, play.now())),
        ((0.0, 0.0), (0.0, 0.0))
    );
}

#[test]
fn a_host_in_a_conversation_does_not_look_around() {
    let mut play = Play::alone(1);
    play.heeds(Own);
    play.goes_on(100);
    play.scene.actors.push(actor(Guest, 2, Some(Entrance::FirstVisit)));
    assert_eq!(play.goes_on(3000), [(Guest, "Peek")]);
    assert_eq!(play.yaw(Own), 0.0);
}

#[test]
fn a_guest_that_nobody_is_home_for_lives_as_if_it_were_home() {
    let alone = |mascot| Play::new(vec![actor(Guest, mascot, Some(Entrance::VisitAgain))]);
    let mut play = alone(1);
    play.goes_on(6000);
    assert_eq!(play.heard, [(Guest, lines::NOBODY_HOME)]);
    assert!(play.yaw(Guest) > 0.0, "it looks at the cushion");

    let mut play = find(alone, |play| play.x < 900.0);
    // Then the own one comes home, where the guest is. They greet each other, and go back together.
    play.goes_on(20_000);
    let away = play.x;
    play.scene.actors.push(actor(Own, 500, Some(Entrance::CameHome)));
    assert!(play.goes_on(1000).contains(&(Guest, "Wave")));
    assert_eq!(play.x, away);
    assert!(play.waits_for(|play| play.x == play.home));
    let meets = |mascot| {
        let mut play = alone(mascot);
        play.goes_on(20_000);
        play.scene.actors.push(actor(Own, mascot + 500, Some(Entrance::CameHome)));
        play
    };
    find(meets, |play| play.heard.contains(&(Own, "あ、来てたの？")));
}

#[test]
fn a_guest_that_is_alone_says_that_it_leaves() {
    let mut play = Play::new(vec![actor(Guest, 1, None)]);
    play.scene.actors[0].leaves_at = Some(0);
    play.goes_on(3000);
    assert_eq!(play.heard, [(Guest, lines::LEAVES)]);
}

#[test]
fn one_that_goes_out_says_so_or_just_goes() {
    let goes = |mascot, hushed| {
        let mut play = Play::alone(mascot);
        play.goes_on(100);
        play.director.set_hushed(hushed, play.now());
        play.scene.actors[0].cue = Some(Cue { id: 2, entrance: Entrance::SetsOut });
        play.goes_on(5000);
        assert_eq!(play.x, 1000.0);
        play.heard
    };
    let said = (1..100).filter(|mascot| goes(*mascot, false) == [(Own, lines::GOODBYE)]).count();
    assert!((20..80).contains(&said), "{said}");
    assert!((1..100).all(|mascot| goes(mascot, true).is_empty()), "nobody is to be disturbed at work");
}

#[test]
fn one_who_was_here_before_waves() {
    let mut play = Play::pair(1, Some(Entrance::VisitAgain));
    assert_eq!(play.goes_on(3000)[..2], [(Guest, "Wave"), (Guest, "EyeSmile")]);
    assert_eq!(play.director.shift(Guest, play.now()).0, 0.0);
}

#[test]
fn they_talk_about_what_has_happened() {
    let says = |play: &Play, line| play.heard.contains(&(Guest, line));
    find(|m| Play::pair(m, Some(Entrance::FirstVisit)), |play| says(play, "おじゃまします"));
    let leaves = |mascot| {
        let mut play = Play::pair(mascot, None);
        play.scene.actors[1].leaves_at = Some(0);
        play
    };
    find(leaves, |play| says(play, "そろそろ帰るね"));
}

#[test]
fn what_one_says_the_other_one_answers() {
    let is_talk = |lines: &[(Place, &str)], talk: &[&str]| {
        lines
            .windows(talk.len())
            .any(|said| said.iter().map(|(_, line)| line).eq(talk) && said.windows(2).all(|two| two[0].0 != two[1].0))
    };
    find(|m| Play::pair(m, None), |play| (0..20).any(|count| is_talk(&play.heard, lines::of(Subject::Small(count)))));
}

#[test]
fn only_the_one_that_is_spoken_to_turns_to_the_person() {
    let mut play = find(|m| Play::pair(m, None), |play| play.director.line().is_some());
    let (speaker, line) = play.director.line().unwrap();
    play.heeds(speaker.other());
    play.step();
    assert_eq!(play.yaw(speaker.other()), 0.0);
    assert_eq!(play.yaw(speaker), TALK * inward(speaker), "it goes on talking");
    assert_eq!(play.director.line(), Some((speaker, line)));
    // Later it has forgotten that, and goes back to what it did.
    play.goes_on(19_000);
    assert_eq!(play.yaw(speaker.other()), 0.0);
    play.goes_on(if play.director.has(speaker.other(), Habit::Linger) { 14_000 } else { 2_000 });
    let watches = play.director.face(speaker.other());
    assert_ne!(watches, (0.0, 0.0));
}

#[test]
fn it_looks_at_the_person_until_the_answer_is_read() {
    let mut play = Play::pair(1, None);
    play.heeds(Guest);
    play.scene.actors[1].thinking = true;
    play.goes_on(60_000);
    assert_eq!((play.yaw(Guest), play.heard.len()), (0.0, 0), "nobody talks into it");
    play.scene.actors[1].thinking = false;
    play.goes_on(15_000);
    assert_eq!(play.yaw(Guest), 0.0);
    // The chat is closed.
    play.heed = None;
    play.step();
    assert_ne!(play.director.face(Guest), (0.0, 0.0));
}

#[test]
fn who_answers_the_person_looks_at_them() {
    let mut both = 0;
    for mascot in 1..40 {
        let mut play = Play::pair(mascot, None);
        play.goes_on(20_000);
        play.heard.clear();
        play.director.hear(Heard { named: None, is_question: true }, play.now());
        play.goes_on(1000);
        if let Some((place, line)) = play.director.line() {
            assert!(["さあ…", "どうだろ", "なんだろね"].contains(&&*line));
            assert_eq!(play.yaw(place), 0.0);
            play.goes_on(8000);
            both += usize::from(play.heard.len() > 1);
        }
    }
    assert!(both > 0);
}

#[test]
fn it_walks_somewhere_and_stays_a_while() {
    let mut play = find(Play::alone, |play| play.director.trip.is_some());
    assert_eq!(play.yaw(Own), -AHEAD);
    while play.director.trip.is_some() {
        play.step();
    }
    let there = play.x;
    assert!(there < 1000.0);
    play.goes_on(60_000);
    assert_eq!(play.x, there);
    assert!(play.waits_for(|play| play.x == 1000.0), "home again");
}

#[test]
fn a_guest_and_its_host_chase_each_other_out_and_home() {
    let mut play = find(|m| Play::pair(m, None), |play| play.director.trip.is_some());
    assert!(play.yaw(Guest) < 0.0 && play.yaw(Own) < 0.0, "both look to the left");
    let mut order = Vec::new();
    let mut behind: f64 = 0.0;
    while play.director.trip.is_some() {
        order.extend(play.step());
        behind = behind.max(play.director.shift(Own, play.now()).0);
    }
    let hops: Vec<_> = order.iter().filter(|(_, motion)| *motion == "LittleHop").map(|(place, _)| *place).collect();
    assert_eq!(hops[..4], [Guest, Own, Guest, Own]);
    assert!((5.0..=23.0).contains(&behind), "still in the window: {behind}");
    assert!(play.x < 1000.0);
    play.goes_on(15_000);
    assert_eq!((play.x, play.director.is_moving()), (1000.0, false));
}

#[test]
fn a_walk_stops_for_the_person() {
    for heeded in [false, true] {
        let mut play = find(Play::alone, |play| play.director.trip.is_some());
        play.goes_on(700);
        if heeded {
            play.heeds(Own)
        } else {
            play.near = true
        }
        play.goes_on(3000);
        assert_eq!(play.x, 940.0, "the hop that has begun ends");
        play.goes_on(15_000);
        assert_eq!(play.x, 940.0);
    }
}

#[test]
fn a_grip_on_the_window_ends_a_game_but_not_a_talk() {
    let mut play = find(|m| Play::pair(m, None), |play| play.director.busy_until.is_some());
    play.director.disturb(play.now());
    assert_eq!(play.goes_on(3000), []);
    let mut play = find(|m| Play::pair(m, None), |play| play.director.line().is_some());
    let line = play.director.line();
    play.director.disturb(play.now());
    play.step();
    assert_eq!(play.director.line(), line);
}

#[test]
fn it_dozes_and_wakes_up_for_the_person() {
    let mut play = find(Play::alone, |play| play.director.dozes(Own));
    play.heeds(Own);
    play.step();
    assert!(!play.director.dozes(Own));
    play.heed = None;
    play.step();
    if play.director.has(Own, Habit::Linger) {
        assert_eq!(play.yaw(Own), 0.0, "it still looks");
        play.goes_on(12_000);
    }
    assert!(play.director.dozes(Own), "and dozes off again");
}

/// The first who has a habit, or who has not.
pub(super) fn with(habit: Habit, has: bool, make: impl Fn(u128) -> Play) -> Play {
    let plays = (1..200).map(|mascot| {
        let mut play = make(mascot);
        play.step();
        play
    });
    plays.into_iter().find(|play| play.director.has(Own, habit) == has).expect("there is one")
}

#[test]
fn one_that_freezes_turns_later() {
    for freezes in [true, false] {
        let mut play = with(Habit::Freeze, freezes, Play::alone);
        play.goes_on(1000);
        play.director.touch(Own, Touch::Stroke, play.now());
        let plays = play.goes_on(500);
        assert_eq!((plays.is_empty(), play.yaw(Own) != 0.0), (freezes, freezes));
        // Whoever goes on does not keep it from turning.
        play.director.touch(Own, Touch::Stroke, play.now());
        play.goes_on(1000);
        assert_eq!(play.yaw(Own), 0.0);
    }
}

#[test]
fn some_look_round_where_they_are_put() {
    for looks in [true, false] {
        let mut play = with(Habit::LookRound, looks, Play::alone);
        for _ in 0..10 {
            play.director.disturb(play.now());
            assert!(!play.goes_on(100).contains(&(Own, "LookAround")), "not while it is moved");
        }
        assert_eq!(play.goes_on(1000).contains(&(Own, "LookAround")), looks);
    }
}

#[test]
fn some_look_after_a_guest_and_some_are_shy() {
    for looks in [true, false] {
        let mut play = with(Habit::LookAfter, looks, |mascot| Play::pair(mascot, None));
        play.scene.actors.pop();
        play.goes_on(500);
        assert_eq!(play.yaw(Own) == TALK * inward(Own), looks);
    }
    let mut play = with(Habit::ShyOfStrangers, true, Play::alone);
    play.scene.actors.push(actor(Guest, 2000, Some(Entrance::FirstVisit)));
    assert!(!play.goes_on(2000).contains(&(Own, "LookAround")));
    assert_eq!(play.yaw(Own), AWAY);
    play.goes_on(3000);
    assert_eq!(play.yaw(Own), -TALK, "it steals a glance");
}

#[test]
fn it_sleeps_until_it_is_called_and_then_asks_who_is_there() {
    let mut firsts = std::collections::HashSet::new();
    for mascot in 1..60 {
        for still in [false, true] {
            let mut play = Play::alone(mascot);
            play.still = still;
            play.scene.actors[0].asleep = true;
            assert_eq!(play.goes_on(600_000), []);
            let look = |eyes: &str| Look {
                version: 2,
                character_id: "human-v1".into(),
                parts: [("eyes".to_owned(), Some(eyes.to_owned()))].into(),
                morphs: Default::default(),
                materials: Default::default(),
                accessories: Default::default(),
            };
            play.scene.actors[0].look = Some(look("eyes-big@1"));
            play.goes_on(100);
            assert!(!play.director.dozes(Own), "it shows its new eyes");
            play.goes_on(3000);
            assert!(play.director.dozes(Own) && play.heard.is_empty());
            assert_eq!(play.x, 1000.0);

            play.scene.actors[0].asleep = false;
            play.scene.actors[0].cue = Some(Cue { id: 1, entrance: Entrance::Born });
            let plays = play.goes_on(5000);
            assert!(!play.director.dozes(Own));
            assert_eq!(plays.is_empty(), still, "{plays:?}");
            assert!(play.heard.is_empty(), "it needs a moment");
            play.goes_on(3000);
            assert!(play.heard[0].1.ends_with(['？', '！']) && play.heard[0].1.contains("だれ"));
            // It is registered then, and nothing begins anew.
            play.scene.actors[0].cue = None;
            assert!(!play.goes_on(1000).contains(&(Own, "SlowToOpen")));
            firsts.insert(play.heard[0].1);
        }
    }
    assert!(firsts.len() >= 6, "{firsts:?}");
}

#[test]
fn they_go_about_while_the_person_works_and_say_nothing() {
    let mut trips = 0;
    for make in [Play::alone as fn(u128) -> Play, |mascot| Play::pair(mascot, None)] {
        for mascot in 1..20 {
            let mut play = make(mascot);
            play.goes_on(1000);
            play.director.set_hushed(true, play.now());
            play.goes_on(20_000);
            play.heard.clear();
            let before = play.director.trips;
            play.goes_on(3_600_000);
            trips += play.director.trips - before;
            assert!(play.heard.is_empty(), "{:?}", play.heard);

            // It is still there for them.
            play.heeds(Own);
            assert!(play.waits_for(|play| play.yaw(Own) == 0.0));
            play.goes_on(25_000);
            play.director.set_hushed(false, play.now());
            assert!(play.goes_on(500).contains(&(Own, "SquishAndStretch")));
        }
    }
    assert!(trips > 100, "{trips}");
}

#[test]
fn what_it_does_on_the_desktop_waits_for_the_person() {
    use crate::antics::Look;
    let mut play = find(Play::alone, |play| play.director.wants_to_play());
    play.director.plays(true, false);
    play.director.shows(Some(Show { lids: 1.0, sign: Some(Sign::Sleep), ..Look::Down.into() }), play.now());
    play.goes_on(3000);
    assert!(play.director.body(Own).lids() > 0.9 && play.director.face(Own) == (0.0, 14.0));
    assert_eq!(play.director.marks(play.now())[0].sign, Sign::Sleep);
    // It does not set out for anything else meanwhile.
    let trips = play.director.trips;
    play.goes_on(1_200_000);
    assert_eq!(play.director.trips, trips);
    assert!(play.director.may_play());
    play.heeds(Own);
    play.goes_on(100);
    assert!(!play.director.may_play() && play.yaw(Own) == 0.0);
    let mut pair = Play::pair(1, None);
    pair.goes_on(100);
    assert!(pair.director.may_play(), "two do it together");
    pair.director.touch(Guest, Touch::Grab, pair.now());
    assert!(!pair.director.may_play());
}

#[test]
fn it_does_not_run_from_a_hand_unless_that_is_the_point() {
    let mut play = Play::alone(1);
    play.near = true;
    play.goes_on(100);
    assert!(!play.director.walks_to(700.0, play.now()));
    play.director.plays(true, true);
    assert!(play.director.walks_to(700.0, play.now()));
    play.goes_on(10_000);
    assert_eq!(play.x, 700.0);
}

fn tale(kind: TaleKind, asked: bool, at: i64) -> Tale {
    Tale {
        visit_id: Uuid::from_u128(9),
        kind,
        host_name: "アキ".into(),
        host_mascot_name: "ミモ".into(),
        text: None,
        asked,
        at,
    }
}

/// Someone who has just come home with something to tell.
fn back(mascot: u128, tales: Vec<Tale>) -> Play {
    let mut play = Play::new(vec![actor(Own, mascot, Some(Entrance::CameHome))]);
    play.scene.tales = tales;
    play
}

#[test]
fn it_tells_by_itself_or_when_it_is_asked_and_once() {
    let mut play = back(1, vec![tale(TaleKind::Played, false, 1), tale(TaleKind::HostSlept, true, 0)]);
    play.goes_on(5000);
    assert_eq!(play.heard, [], "it has only just come home");
    assert!(play.waits_for(|play| !play.heard.is_empty()));
    assert_eq!(play.heard, [(Own, "ミモと遊んだ！")]);
    let visit = Uuid::from_u128(9);
    assert_eq!(play.director.told(), [(visit, TaleKind::Played)]);
    // Nobody else has heard of it yet, and it does not tell it again.
    play.goes_on(100_000);
    assert_eq!(play.director.told(), []);
    play.heard.clear();
    play.heeds(Own);
    play.goes_on(6000);
    assert_eq!(play.heard, [(Own, "ミモ、寝てた")]);
    assert_eq!(play.director.told(), [(visit, TaleKind::HostSlept)]);
}

#[test]
fn it_keeps_quiet_while_the_person_works_and_what_is_for_later() {
    let later = tale(TaleKind::Played, false, i64::MAX);
    let mut play = back(1, vec![later]);
    play.goes_on(600_000);
    play.heeds(Own);
    play.goes_on(6000);
    assert!(play.director.told().is_empty(), "it has not come back to its mind yet");

    let mut play = back(1, vec![tale(TaleKind::Played, false, 0)]);
    play.goes_on(100);
    play.director.set_hushed(true, play.now());
    play.goes_on(600_000);
    assert_eq!(play.heard, []);
    play.heeds(Own);
    play.goes_on(6000);
    assert_eq!(play.heard.len(), 1, "but it is there for them");
}

#[test]
fn a_message_is_announced_and_not_read_out() {
    let message = Tale { text: Some("また来てね".into()), ..tale(TaleKind::Message, false, 0) };
    let mut play = back(1, vec![message]);
    assert!(play.waits_for(|play| !play.heard.is_empty()));
    play.goes_on(600_000);
    assert_eq!(play.heard.iter().filter(|(_, line)| *line == "アキから伝言だよ").count(), 1);
    assert_eq!(play.director.told(), [], "the person has not heard it yet");
}

#[test]
fn a_new_guest_says_that_it_has_a_loose_tongue() {
    let comes = |entrance, loose| {
        let mut play = Play::new(vec![actor(Own, 1, None), actor(Guest, 2, Some(entrance))]);
        play.scene.actors[1].loose = loose;
        play
    };
    let says = |play: &Play| play.heard.iter().filter(|(_, line)| *line == lines::LOOSE_TONGUE).count();
    for (entrance, loose, times) in
        [(Entrance::FirstVisit, true, 1), (Entrance::FirstVisit, false, 0), (Entrance::VisitAgain, true, 0)]
    {
        let mut play = comes(entrance, loose);
        play.goes_on(120_000);
        assert_eq!(says(&play), times);
    }
    // Whoever wants to talk to it hears it at once.
    let mut play = comes(Entrance::FirstVisit, true);
    play.goes_on(3000);
    play.heeds(Guest);
    play.goes_on(1500);
    assert_eq!(says(&play), 1);
}

#[test]
fn how_attached_it_is_shows_when_it_comes_home() {
    let comes = |fondness| {
        let mut play = back(1, Vec::new());
        play.scene.actors[0].fondness = fondness;
        let plays = play.goes_on(3000);
        (plays, play.yaw(Own) == 0.0)
    };
    assert_eq!(comes(Fondness::Close), (vec![(Own, "ComeCloser"), (Own, "EyeSmile")], true));
    assert_eq!(comes(Fondness::Plain), (vec![(Own, "SlowNod")], true));
    assert_eq!(comes(Fondness::Apart), (vec![(Own, "SlowNod")], false));

    let glimpses = |fondness| {
        let mut play = Play::alone(1);
        play.scene.actors[0].fondness = fondness;
        play.goes_on(3_600_000).iter().filter(|(_, motion)| *motion == "EyeSmile").count()
    };
    assert!((2..15).contains(&glimpses(Fondness::Close)));
    assert_eq!(glimpses(Fondness::Plain), 0);
}

#[test]
fn where_they_sit_tells_how_they_get_along() {
    let gap = |bond| {
        let mut play = Play::pair(1, None);
        play.scene.actors[1].bond = bond;
        play.goes_on(5000);
        play.director.shift(Own, play.now()).0 - play.director.shift(Guest, play.now()).0
    };
    assert_eq!([Bond::Close, Bond::Plain, Bond::Distant].map(gap), [-2.0 * NEARER, 0.0, 2.0 * NEARER]);
    // After a quarrel they do not even look at each other.
    let distant = |mascot| {
        let mut play = Play::pair(mascot, None);
        play.scene.actors[1].bond = Bond::Distant;
        play
    };
    let mut play = find(distant, |play| play.director.room.is_cross());
    assert!(play.heard.last().is_some_and(|(_, line)| *line == "ふん"), "{:?}", play.heard);
    play.goes_on(10_000);
    for _ in 0..1000 {
        play.goes_on(1000);
        assert!(play.yaw(Own) >= 0.0 && play.yaw(Guest) <= 0.0);
    }
    let sorry = |mascot| {
        let mut play = Play::pair(mascot, Some(Entrance::VisitAgain));
        play.scene.actors[1].bond = Bond::MadeUp;
        play
    };
    find(sorry, |play| play.heard.contains(&(Guest, "このまえは、ごめん")));
}

#[test]
fn nothing_is_made_up_for_after_a_sleep() {
    let mut play = find(|m| Play::pair(m, None), |play| play.director.is_moving());
    play.at += Duration::from_secs(3600);
    assert_eq!(play.goes_on(5000), []);
    assert_eq!(play.director.line(), None);
}

fn hides(play: &mut Play) {
    play.director.set_seen(false, play.now());
    play.frame = Duration::from_secs(1);
}

fn shows(play: &mut Play) {
    play.director.set_seen(true, play.now());
    play.frame = ms(50);
}

#[test]
fn it_makes_no_difference_to_the_two_whether_they_are_seen() {
    let mut lived = Vec::new();
    for mascot in 1..=8 {
        let run = |seen| {
            let mut play = Play::pair(mascot, Some(Entrance::VisitAgain));
            play.frame = ms(200);
            play.director.set_seen(seen, play.now());
            let plays = play.goes_on(2 * 3_600_000);
            (plays, play.x, play.director.deeds(), play.heard)
        };
        let (seen, unseen) = (run(true), run(false));
        assert_eq!(seen, unseen);
        lived.extend(unseen.2.into_iter().map(|(_, deed)| deed));
    }
    assert!(lived.contains(&Deed::Chat) && lived.contains(&Deed::Play));
}

#[test]
fn a_walk_that_nobody_sees_leads_somewhere() {
    let mut play = find(
        |mascot| {
            let mut play = Play::alone(mascot);
            hides(&mut play);
            play
        },
        |play| play.x < 900.0 && play.director.trip.is_none(),
    );
    let there = play.x;
    shows(&mut play);
    assert!(!play.goes_on(1000).contains(&(Own, "LittleHop")), "no hop is made again");
    assert_eq!(play.x, there);
}

#[test]
fn what_is_for_the_person_waits_until_they_can_see_it() {
    let mut play = back(1, vec![tale(TaleKind::Played, false, 0)]);
    hides(&mut play);
    play.goes_on(3_600_000);
    assert_eq!((play.director.told(), play.heard.len()), (Vec::new(), 0));
    shows(&mut play);
    play.goes_on(5000);
    assert_eq!(play.director.told(), [], "they look at it first");
    assert!(play.waits_for(|play| !play.heard.is_empty()));
    assert_eq!(play.director.told().len(), 1);
}

#[test]
fn an_answer_waits_for_a_while_and_not_forever() {
    let answers = |time| {
        (1..40).any(|mascot| {
            let mut play = Play::pair(mascot, None);
            play.goes_on(100);
            hides(&mut play);
            play.director.hear(Heard { named: Some(Own), is_question: true }, play.now());
            play.goes_on(time);
            let is_answer = |(_, line): &(Place, &str)| ["さあ…", "どうだろ", "なんだろね"].contains(line);
            assert!(!play.heard.iter().any(is_answer));
            shows(&mut play);
            play.goes_on(3000);
            play.heard.iter().any(is_answer)
        })
    };
    assert!(answers(20_000));
    assert!(!answers(70_000));
}

#[test]
fn it_opens_its_eyes_for_the_first_time_when_someone_sees_it() {
    let mut play = Play::new(vec![actor(Own, 1, Some(Entrance::Born))]);
    hides(&mut play);
    assert!(!play.goes_on(20_000).contains(&(Own, "SlowToOpen")));
    assert_eq!(play.heard, []);
    shows(&mut play);
    assert!(play.goes_on(100).contains(&(Own, "SlowToOpen")));
    play.goes_on(8000);
    assert_eq!(play.heard.len(), 1);
}

#[test]
fn with_reduced_motion_nobody_hops() {
    for mascot in 1..5 {
        let mut play = Play::pair(mascot, None);
        play.still = true;
        let plays = play.goes_on(1_800_000);
        assert!(plays.iter().all(|(_, motion)| LISTENS.contains(motion)), "{plays:?}");
        assert_eq!(play.x, 1000.0);
    }
}
