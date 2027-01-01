//! What is to be seen when a mascot comes, goes, or wakes up for the first time.

use super::*;

/// When a guest begins to think of going home, in milliseconds before that.
const LEAVES_SOON: i64 = 3 * 60_000;
/// A shy one turns away from someone new, looks, turns away again, and looks.
const SHY: [(Toward, u64); 5] =
    [(Toward::Away, 4000), (Toward::Other, 1200), (Toward::Away, 5000), (Toward::Other, 1500), (Toward::Away, 6000)];
/// From when a mascot opens its eyes for the first time until it sees where it is, and until it asks who is there.
const WAKES: Duration = ms(1800);
const ASKS: Duration = ms(5200);
const LOOKS_OUT: Duration = ms(600);

impl Director {
    /// Looks for what a guest could talk about.
    pub(super) fn notice_topics(&mut self, scene: &Scene, now: Instant) {
        let guest = scene.actors.iter().find(|a| a.place == Place::Guest);
        let (Some(actor), Some(_)) = (guest, &self.guest) else { return };
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        if !self.farewell && actor.leaves_at.is_some_and(|at| at - clock <= LEAVES_SOON) {
            self.farewell = true;
            if self.own.is_some() {
                self.room.happens(Place::Guest, Topic::LeavesSoon);
            } else if !self.hushed {
                self.say(Place::Guest, lines::LEAVES.into(), false, now);
            }
        }
    }

    /// A guest that finds only the cushion.
    pub(super) fn miss_the_host(&mut self, now: Instant) {
        self.beat(now, Place::Guest, "Peek");
        self.beat(now + ms(2000), Place::Guest, "LookAround");
        self.glance(Place::Guest, Toward::Other, now + ms(4500), LINGERS);
        self.busy_until = Some(now + ms(4500));
        if !self.hushed {
            self.say(Place::Guest, lines::NOBODY_HOME.into(), false, now + ms(3000));
        }
    }

    pub(super) fn enter(&mut self, place: Place, entrance: Entrance, now: Instant) {
        match entrance {
            Entrance::FirstVisit | Entrance::VisitAgain if self.own.is_none() => self.miss_the_host(now),
            Entrance::Born => self.wake(place, now),
            Entrance::CameHome if self.guest.is_some() => {
                self.room.comes_home(place);
                self.room.happens(place, Topic::CameBack);
                self.beat(now, place, "PerkLittleHop");
                self.beat(now + FOLLOWS, Place::Guest, "Wave");
                self.glance(place, Toward::Other, now, GLANCES);
                self.glance(Place::Guest, Toward::Other, now + FOLLOWS, GLANCES);
                self.busy_until = Some(now + ms(2700));
            }
            Entrance::CameHome => {
                self.room.comes_home(place);
                match self.fondness {
                    // Straight to the person.
                    Fondness::Close => {
                        self.glance(place, Toward::Person, now, HEEDS);
                        if !self.still {
                            self.beat(now, place, "ComeCloser");
                            self.beat(now + ms(1900), place, "EyeSmile");
                        }
                    }
                    Fondness::Plain => {
                        self.glance(place, Toward::Person, now, GLANCES);
                        self.beat(now, place, "SlowNod");
                    }
                    Fondness::Apart => self.beat(now, place, "SlowNod"),
                }
            }
            Entrance::SetsOut => {
                self.stop_moving();
                self.busy_until = Some(now + GOES);
                if self.room.says_goodbye(place) && !self.hushed {
                    self.say(place, lines::GOODBYE.into(), false, now);
                } else {
                    self.glance(place, Toward::Away, now, GOES);
                }
            }
            Entrance::FirstVisit => {
                self.room.happens(place, Topic::FirstVisit);
                self.beat(now, place, "Peek");
                self.steps_out = (!self.still).then_some(now + LOOKS_OUT);
                if self.has(Place::Own, Habit::ShyOfStrangers) {
                    self.glances(Place::Own, now + LOOKS_OUT, &SHY);
                } else if self.heeded.is_none_or(|(heeded, _)| heeded != Place::Own) {
                    self.beat(now + LOOKS_OUT, Place::Own, "LookAround");
                }
                if self.has(place, Habit::ShyOfStrangers) {
                    self.glances(place, now + LOOKS_OUT + STEPS_OUT, &SHY);
                }
                self.busy_until = Some(now + LOOKS_OUT + STEPS_OUT);
            }
            Entrance::VisitAgain => {
                self.room.happens(place, Topic::VisitAgain);
                self.beat(now, place, "Wave");
                self.beat(now + ms(1900), place, "EyeSmile");
                self.busy_until = Some(now + ms(2700));
            }
        }
    }

    /// It opens its eyes for the first time, does the first thing that comes to it, and asks who is there.
    pub(super) fn wake(&mut self, place: Place, now: Instant) {
        let Some(temper) = self.room.mind(place).map(|mind| mind.traits.temper()) else { return };
        use Toward::{Away, Person, Up};
        // What it looks at, and what it does then.
        let (ways, motions): (Ways, &[(u64, &'static str)]) = match temper {
            Temper::Outgoing => (&[(Person, 20_000)], &[(0, "ComeCloser"), (1900, "PerkLittleHop")]),
            Temper::Reserved => (&[(Person, 1500), (Away, 2200), (Person, 9000)], &[(300, "DoubleBlink")]),
            Temper::Curious => (&[(Up, 1200), (Person, 14_000)], &[(0, "LookAround"), (2200, "CuriousTilt")]),
            Temper::Warm => (&[(Person, 16_000)], &[(300, "EyeSmile"), (1900, "SlowNod")]),
            Temper::Anxious => {
                (&[(Away, 1600), (Person, 700), (Away, 1500), (Person, 5000), (Away, 2500)], &[(0, "LittleShiver")])
            }
            Temper::Proper => (&[(Person, 14_000)], &[(500, "TakeABow")]),
            Temper::Sleepy => (&[(Person, 900), (Up, 2300), (Person, 9000)], &[(900, "ChinDip"), (2300, "SlowToOpen")]),
        };
        self.glances(place, now + WAKES, ways);
        if !self.still {
            self.beat(now, place, "SlowToOpen");
            for (at, motion) in motions {
                self.beat(now + WAKES + ms(*at), place, *motion);
            }
        }
        self.busy_until = Some(now + ASKS);
        self.say(place, lines::who_is_there(temper).into(), false, now + ASKS);
    }
}
