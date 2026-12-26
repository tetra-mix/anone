use crate::mind::Dice;
use anone_core::types::{Habit, Nature};
use uuid::Uuid;

/// What a mascot is like. The Big Five come first, and what decides about its days follows from them. All of it goes from 0
/// to 100.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Traits {
    pub extraversion: f32,
    pub openness: f32,
    pub agreeableness: f32,
    pub neuroticism: f32,
    pub conscientiousness: f32,

    pub curiosity: f32,
    pub sociability: f32,
    pub touch_affinity: f32,
    pub expressiveness: f32,
}

/// What stands out most in a mascot. It shows in the first thing it ever does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Temper {
    Outgoing,
    Reserved,
    Curious,
    Warm,
    Anxious,
    Proper,
    Sleepy,
}

/// Nobody is born average in everything: one of the five is at least this far from the middle.
const STANDS_OUT: f32 = 20.0;
/// How far two mascots with the same five may still differ in the rest, to either side.
const OWN_WAY: f32 = 8.0;
/// Habits that a mascot is born with.
const BORN_WITH: usize = 2;

impl Traits {
    /// The same on every PC. What it was born with needs nobody to keep it, and `nature` is what has changed since.
    pub fn of(mascot: Uuid, nature: &Nature) -> Self {
        let mut five = born(mascot);
        let shifts = &nature.shifts;
        let shifts =
            [shifts.extraversion, shifts.openness, shifts.agreeableness, shifts.neuroticism, shifts.conscientiousness];
        for (value, shift) in five.iter_mut().zip(shifts) {
            *value = (*value + f32::from(shift)).clamp(0.0, 100.0);
        }
        let [extraversion, openness, agreeableness, neuroticism, conscientiousness] = five;
        let mut dice = Dice::new(mascot, 2);
        let mut own_way = |value: f32| (value + dice.up_to(2.0 * OWN_WAY) - OWN_WAY).clamp(0.0, 100.0);
        Self {
            extraversion,
            openness,
            agreeableness,
            neuroticism,
            conscientiousness,
            curiosity: own_way(openness),
            sociability: own_way(extraversion),
            touch_affinity: own_way(0.6 * agreeableness + 0.4 * (100.0 - neuroticism)),
            expressiveness: own_way(0.7 * extraversion + 0.3 * neuroticism),
        }
    }

    pub fn temper(&self) -> Temper {
        let far = |value: f32| value - 50.0;
        let all = [
            (Temper::Outgoing, far(self.extraversion)),
            (Temper::Reserved, -far(self.extraversion)),
            (Temper::Curious, far(self.openness)),
            (Temper::Warm, far(self.agreeableness)),
            (Temper::Anxious, far(self.neuroticism)),
            (Temper::Proper, far(self.conscientiousness)),
            (Temper::Sleepy, -far(self.conscientiousness)),
        ];
        all.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).expect("there are some").0
    }
}

/// Extraversion, openness, agreeableness, neuroticism and conscientiousness, from 20 to 80.
fn born(mascot: Uuid) -> [f32; 5] {
    let mut dice = Dice::new(mascot, 0);
    let mut five = [0.0; 5].map(|_: f32| (20.0 + dice.up_to(61.0)).floor());
    if five.iter().all(|value| (value - 50.0).abs() < STANDS_OUT) {
        let one = &mut five[dice.up_to(5.0) as usize];
        *one = if *one < 50.0 { 50.0 - STANDS_OUT } else { 50.0 + STANDS_OUT };
    }
    five
}

/// Two that it was born with, because they suit it, and those it has picked up.
pub fn habits(mascot: Uuid, nature: &Nature) -> Vec<Habit> {
    let [extraversion, openness, agreeableness, neuroticism, conscientiousness] = born(mascot);
    let mut dice = Dice::new(mascot, 3);
    let mut fits = [
        (Habit::ShyOfStrangers, neuroticism),
        (Habit::WalkBeforeBed, conscientiousness),
        (Habit::Freeze, 0.5 * neuroticism + 0.5 * (100.0 - extraversion)),
        (Habit::LookUp, agreeableness),
        (Habit::LookRound, openness),
        (Habit::SlowToWake, 100.0 - conscientiousness),
        (Habit::Linger, extraversion),
        (Habit::LookAfter, 0.5 * agreeableness + 0.5 * extraversion),
    ]
    .map(|(habit, fit)| (habit, fit + dice.up_to(20.0)));
    fits.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut habits: Vec<_> = fits[..BORN_WITH].iter().map(|(habit, _)| *habit).collect();
    for habit in &nature.habits {
        if !habits.contains(habit) {
            habits.push(*habit);
        }
    }
    habits
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_core::types::Shifts;
    use std::collections::HashSet;

    fn many() -> impl Iterator<Item = Uuid> {
        (1..=500).map(|n| Uuid::from_u128(n * 7919))
    }

    #[test]
    fn nobody_is_average_and_everyone_is_the_same_everywhere() {
        let nature = Nature::default();
        let mut tempers = HashSet::new();
        for mascot in many() {
            let five = born(mascot);
            assert!(five.iter().all(|value| (20.0..=80.0).contains(value)), "{five:?}");
            assert!(five.iter().any(|value| (value - 50.0).abs() >= STANDS_OUT), "{five:?}");
            assert_eq!(Traits::of(mascot, &nature), Traits::of(mascot, &nature));
            assert_eq!(habits(mascot, &nature).len(), BORN_WITH);
            tempers.insert(Traits::of(mascot, &nature).temper());
        }
        assert_eq!(tempers.len(), 7, "there is one of each");
    }

    /// The server decides with the same numbers when a mascot goes out.
    #[test]
    fn the_server_knows_the_same_mascots() {
        #[derive(serde::Deserialize)]
        struct Known {
            id: Uuid,
            nature: Nature,
            five: [f32; 5],
            sociability: f32,
        }
        let known = include_str!("../../../packages/contracts/fixtures/traits.json");
        for known in serde_json::from_str::<Vec<Known>>(known).unwrap() {
            let t = Traits::of(known.id, &known.nature);
            let five = [t.extraversion, t.openness, t.agreeableness, t.neuroticism, t.conscientiousness];
            assert_eq!(five, known.five);
            assert!((t.sociability - known.sociability).abs() < 0.001);
        }
    }

    #[test]
    fn every_habit_is_someones() {
        let seen: Vec<_> = many().flat_map(|mascot| habits(mascot, &Nature::default())).collect();
        use Habit::*;
        for habit in [ShyOfStrangers, WalkBeforeBed, Freeze, LookUp, LookRound, SlowToWake, Linger, LookAfter] {
            let share = seen.iter().filter(|other| **other == habit).count();
            assert!((25..=350).contains(&share), "{habit:?}: {share} of 500");
        }
    }

    #[test]
    fn a_nature_adds_to_what_it_was_born_with() {
        let shifts = Shifts { agreeableness: 10, neuroticism: -10, ..Shifts::default() };
        let all = vec![Habit::LookUp, Habit::Freeze, Habit::LookRound];
        let nature = Nature { shifts, habits: all.clone(), ..Nature::default() };
        for mascot in many() {
            let (before, after) = (Traits::of(mascot, &Nature::default()), Traits::of(mascot, &nature));
            assert!(after.touch_affinity > before.touch_affinity + 9.0);
            assert_eq!(after.sociability, before.sociability);
            let habits = habits(mascot, &nature);
            assert!(all.iter().all(|habit| habits.contains(habit)) && habits.len() <= 5);
        }
    }
}
