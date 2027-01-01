use crate::{
    overlay::{Bubble, Painter},
    size::Size,
};
use anone_core::{Place, Says, Scene};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// How long the last of an answer stays after it can have been read.
const LINGERS: Duration = Duration::from_secs(4);

/// The same for what it asks the person. They may just be looking at something else, and it waits for an answer.
const WAITS: Duration = Duration::from_secs(15);

/// Enough to read it without a hurry.
pub fn reading(text: &str) -> Duration {
    Duration::from_millis(1400 + 110 * text.chars().count() as u64)
}

/// Shows the answers to the person: one bubble after the other, and then none.
#[derive(Default)]
pub struct Speech {
    turn: Option<Uuid>,
    text: String,
    bubbles: Vec<Bubble>,
    /// What they were made for.
    size: Size,
    /// The bubble that is shown, and since when.
    at: usize,
    since: Option<Instant>,
    done: bool,
    read: bool,
}

impl Speech {
    /// What is to be seen at `now`, by whom, and whether the person is meant.
    pub fn tick(&mut self, scene: &Scene, painter: &Painter, now: Instant) -> Option<(Place, &Bubble, bool)> {
        let said = scene.actors.iter().filter_map(|actor| Some((actor.place, actor.says.as_ref()?)));
        let (place, Says { turn, text, done, aside, .. }) = said.max_by_key(|(_, says)| says.at)?;
        if self.turn != Some(*turn) {
            *self = Self { turn: Some(*turn), ..Self::default() };
        }
        if self.read {
            return None;
        }
        if self.bubbles.is_empty() || self.text != *text || self.size != painter.size {
            let before = self.bubbles.iter().take(self.at).map(letters).sum();
            self.text.clone_from(text);
            self.size = painter.size;
            self.bubbles = painter.bubbles(text);
            // It goes on with the letter that was the first one.
            let ends = self.bubbles.iter().scan(0, |end, bubble| {
                *end += letters(bubble);
                Some(*end)
            });
            self.at = ends.take_while(|end| *end <= before).count();
        }
        if self.done != *done {
            // What came last is still new.
            self.done = *done;
            if self.at + 1 == self.bubbles.len() {
                self.since = Some(now);
            }
        }
        let since = *self.since.get_or_insert(now);
        let shown = now.saturating_duration_since(since);
        let last = self.at + 1 >= self.bubbles.len();
        let enough = reading(&self.bubbles[self.at.min(self.bubbles.len() - 1)].text);
        if !last && shown >= enough {
            self.at += 1;
            self.since = Some(now);
        } else if last && self.done && shown >= enough + if !aside && text.ends_with('？') { WAITS } else { LINGERS } {
            self.read = true;
            return None;
        }
        self.at = self.at.min(self.bubbles.len() - 1);
        Some((place, &self.bubbles[self.at], !aside))
    }
}

/// How many there are, however the lines are broken.
fn letters(bubble: &Bubble) -> usize {
    bubble.text.chars().filter(|letter| !letter.is_whitespace()).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_core::Actor;

    #[test]
    fn shows_an_answer_bubble_by_bubble() {
        let painter = Painter::new();
        let start = Instant::now();
        let mut speech = Speech::default();
        let mut seen = |seconds: u64, turn: u128, text: &str, done| {
            let says = Says { turn: Uuid::from_u128(turn), text: text.into(), done, at: turn as i64, aside: false };
            let actor = Actor {
                mascot_id: Uuid::nil(),
                place: Place::Own,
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
                says: Some(says),
                cue: None,
            };
            let scene = Scene { actors: vec![actor], ..Scene::default() };
            let now = start + Duration::from_secs(seconds);
            speech.tick(&scene, &painter, now).map(|(_, bubble, _)| bubble.text.clone())
        };
        assert_eq!(seen(0, 1, "", false).as_deref(), Some("…"));
        assert_eq!(seen(1, 1, "うん、", false).as_deref(), Some("うん、"));
        assert_eq!(seen(60, 1, "うん、聞いてるよ。", false).as_deref(), Some("うん、聞いてるよ。"), "it is not over");
        assert!(seen(61, 1, "うん、聞いてるよ。", true).is_some());
        assert!(seen(64, 1, "うん、聞いてるよ。", true).is_some());
        assert!(seen(70, 1, "うん、聞いてるよ。", true).is_none());

        assert!(seen(71, 3, "なにしてるの？", true).is_some());
        assert!(seen(81, 3, "なにしてるの？", true).is_some(), "it waits for an answer");
        assert!(seen(95, 3, "なにしてるの？", true).is_none());

        let long: String = (0..30).map(|n| format!("{n}つめのはなし。")).collect();
        let first = seen(100, 4, &long, true).unwrap();
        assert!(long.starts_with(&first.replace('\n', "")));
        let second = seen(120, 4, &long, true).unwrap();
        assert_ne!(first, second);
        assert!(long[first.replace('\n', "").len()..].starts_with(&second.replace('\n', "")), "nothing is left out");
    }
}
