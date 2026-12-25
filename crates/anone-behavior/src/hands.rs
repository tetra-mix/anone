use std::time::{Duration, Instant};

/// How often to look whether the person does something.
const LOOKS: Duration = Duration::from_secs(5);
/// Someone who thinks for a moment still works.
const THINKS: Duration = Duration::from_secs(30);
const BUSY: Duration = Duration::from_secs(120);
const FREE: Duration = Duration::from_secs(60);

/// Whether the person has their hands full. All that is known of what they do is how long ago they last did something.
#[derive(Debug, Default)]
pub struct Hands {
    looked: Option<Instant>,
    /// Since when they go on without a pause.
    since: Option<Instant>,
    is_busy: bool,
}

impl Hands {
    /// `idle` is how long the keyboard and the mouse have been at rest, and None where the system does not tell. It is
    /// only asked for now and then. `is_ours` is while the person has to do with the mascots, which is not work.
    pub fn look(&mut self, now: Instant, is_ours: bool, idle: impl FnOnce() -> Option<Duration>) -> bool {
        if is_ours {
            self.since = None;
        }
        if self.looked.is_some_and(|at| now < at + LOOKS) {
            return self.is_busy;
        }
        let slept = self.looked.replace(now).is_some_and(|at| now > at + THINKS);
        let Some(idle) = idle() else {
            *self = Self { looked: self.looked, ..Self::default() };
            return false;
        };
        if idle >= THINKS || slept || is_ours {
            self.since = None;
        } else {
            let since = *self.since.get_or_insert(now);
            self.is_busy |= now - since >= BUSY;
        }
        self.is_busy &= idle < FREE;
        self.is_busy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goes on for so many seconds. The person does something every `every` seconds.
    fn goes_on(hands: &mut Hands, now: &mut Instant, time: u64, every: Option<u64>, is_ours: bool) -> bool {
        let mut is_busy = false;
        for second in 1..=time {
            *now += Duration::from_secs(1);
            let idle = every.map_or(second, |every| second % every);
            is_busy = hands.look(*now, is_ours, || Some(Duration::from_secs(idle)));
        }
        is_busy
    }

    #[test]
    fn it_takes_a_while_to_be_busy_and_a_pause_to_be_free() {
        let (mut hands, mut now) = (Hands::default(), Instant::now());
        assert!(!goes_on(&mut hands, &mut now, 110, Some(20), false));
        assert!(goes_on(&mut hands, &mut now, 20, Some(20), false));
        assert!(goes_on(&mut hands, &mut now, 50, None, false), "a short pause");
        assert!(goes_on(&mut hands, &mut now, 10, Some(5), false));
        assert!(!goes_on(&mut hands, &mut now, 70, None, false));
        assert!(!goes_on(&mut hands, &mut now, 100, Some(5), false), "it counts from the start");
    }

    #[test]
    fn now_and_then_is_not_busy_and_neither_is_playing_with_a_mascot() {
        let (mut hands, mut now) = (Hands::default(), Instant::now());
        assert!(!goes_on(&mut hands, &mut now, 3600, Some(45), false));
        assert!(!goes_on(&mut hands, &mut now, 3600, Some(2), true));
        assert!(goes_on(&mut hands, &mut now, 130, Some(2), false));
        assert!(goes_on(&mut hands, &mut now, 10, Some(2), true), "to click one does not mean to be free");
    }

    #[test]
    fn where_nobody_tells_the_person_is_free() {
        let (mut hands, now) = (Hands::default(), Instant::now());
        assert!((0..1000).all(|n| !hands.look(now + LOOKS * n, false, || None)));
    }
}
