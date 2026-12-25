use ambit::{Error, Rect, Renderer, Result};
use anone_core::{Actor, Place, Scene};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Everyone looks the same until mascots have looks of their own.
const CHARACTER: &str = "soft-boy";
/// How long a motion may wait for the one before it to end. Later it would no longer fit what happened.
const CUE_WAITS: Duration = Duration::from_secs(2);

/// The mascots on show, as the renderer knows them.
pub struct Cast {
    renderer: Renderer,
    members: Vec<Member>,
}

struct Member {
    place: Place,
    mascot: Uuid,
    thinking: bool,
    reduced_motion: bool,
    cue: Option<u64>,
    /// A motion that has not started yet, and until when it may.
    waiting: Option<(&'static str, Instant)>,
}

/// The number of an actor. There is one for each place, so that a mascot that follows another takes it over.
fn number(place: Place) -> u64 {
    match place {
        Place::Own => 1,
        Place::Guest => 2,
    }
}

impl Cast {
    pub fn new(renderer: Renderer) -> Self {
        Self { renderer, members: Vec::new() }
    }

    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    /// Makes the cast that of `scene`. The same scene again changes nothing.
    pub fn set(&mut self, scene: &Scene, reduced_motion: bool, now: Instant) -> Result {
        let renderer = &mut self.renderer;
        self.members.retain(|member| {
            let stays = scene.actors.iter().any(|a| a.place == member.place && a.mascot_id == member.mascot);
            if !stays {
                renderer.unload(number(member.place));
            }
            stays
        });
        for actor in &scene.actors {
            let number = number(actor.place);
            let known = self.members.iter().position(|m| m.place == actor.place);
            let index = match known {
                Some(index) => index,
                None => {
                    renderer.load(number, CHARACTER)?;
                    self.members.push(Member::new(actor));
                    self.members.len() - 1
                }
            };
            let member = &mut self.members[index];
            if member.reduced_motion != reduced_motion {
                renderer.set_reduced_motion(number, reduced_motion)?;
                member.reduced_motion = reduced_motion;
            }
            if member.thinking != actor.thinking {
                renderer.set_activity(number, if actor.thinking { "Thinking" } else { "None" })?;
                member.thinking = actor.thinking;
            }
            if let Some(cue) = actor.cue.filter(|cue| member.cue != Some(cue.id)) {
                member.cue = Some(cue.id);
                member.waiting = Some((cue.motion.name(), now + CUE_WAITS));
            }
        }
        Ok(())
    }

    /// Moves everyone on and draws them, the own mascot in front.
    pub fn draw(&mut self, place: impl Fn(Place) -> Rect, step: Duration, now: Instant) -> Result {
        for member in &mut self.members {
            let Some((motion, until)) = member.waiting else { continue };
            match self.renderer.play(number(member.place), motion) {
                Err(Error::Blocked) if now < until => {}
                Ok(()) | Err(Error::Blocked) => member.waiting = None,
                Err(error) => return Err(error),
            }
        }
        let mut placements: Vec<_> = self.members.iter().map(|m| (number(m.place), place(m.place))).collect();
        placements.sort_by_key(|(number, _)| std::cmp::Reverse(*number));
        self.renderer.frame(&placements, step)
    }
}

impl Member {
    fn new(actor: &Actor) -> Self {
        Self {
            place: actor.place,
            mascot: actor.mascot_id,
            thinking: false,
            reduced_motion: false,
            cue: None,
            waiting: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambit::{DEV_CATALOG, Surface};
    use anone_core::{Cue, Motion};
    use std::path::Path;

    const STEP: Duration = Duration::from_millis(33);

    fn actor(place: Place, mascot: u128) -> Actor {
        Actor {
            mascot_id: Uuid::from_u128(mascot),
            place,
            name: "ミモ".into(),
            owner_name: None,
            pin: None,
            thinking: false,
            cue: None,
        }
    }

    fn at(place: Place) -> Rect {
        Rect { x: if place == Place::Own { 100 } else { 0 }, y: 0, width: 100, height: 100 }
    }

    struct Show {
        cast: Cast,
        now: Instant,
    }

    impl Show {
        fn new() -> Self {
            let surface = Surface::offscreen(200, 100).unwrap();
            Self { cast: Cast::new(Renderer::new(surface, Path::new(DEV_CATALOG)).unwrap()), now: Instant::now() }
        }

        fn frames(&mut self, actors: &[Actor], count: usize) -> Vec<u8> {
            let scene = Scene { actors: actors.to_vec(), ..Scene::default() };
            for _ in 0..count {
                self.now += STEP;
                self.cast.set(&scene, false, self.now).unwrap();
                self.cast.draw(at, STEP, self.now).unwrap();
            }
            self.cast.renderer.read().unwrap()
        }
    }

    /// Whether anything is drawn in the place.
    fn seen(picture: &[u8], place: Place) -> bool {
        let left = at(place).x as usize;
        picture.chunks(4).enumerate().any(|(i, pixel)| (left..left + 100).contains(&(i % 200)) && pixel[3] > 0)
    }

    // One test, because there can be one renderer at a time and it belongs to one thread.
    #[test]
    fn follows_the_scene() {
        let own = actor(Place::Own, 1);
        let mut show = Show::new();
        let first = show.frames(std::slice::from_ref(&own), 1);
        assert!(seen(&first, Place::Own) && !seen(&first, Place::Guest));
        // The same scene again and again does not start it anew: it goes on breathing.
        assert_ne!(show.frames(std::slice::from_ref(&own), 30), first);

        let guest = actor(Place::Guest, 2);
        let both = show.frames(&[own.clone(), guest.clone()], 1);
        assert!(seen(&both, Place::Own) && seen(&both, Place::Guest));

        // Another guest in the place of the first, and then the own mascot goes out.
        let other = actor(Place::Guest, 3);
        assert!(seen(&show.frames(&[own.clone(), other.clone()], 1), Place::Guest));
        let left = show.frames(std::slice::from_ref(&other), 1);
        assert!(!seen(&left, Place::Own) && seen(&left, Place::Guest));
        assert!(show.frames(&[], 1).iter().all(|&byte| byte == 0));
        drop(show);

        // The same time has passed for all of these, so only what was asked for makes a difference.
        let cued = Actor { cue: Some(Cue { id: 7, motion: Motion::SlowNod }), ..own.clone() };
        let run = |actor: &Actor| {
            let mut show = Show::new();
            let actors = std::slice::from_ref(actor);
            (show.frames(actors, 15), show.cast.members[0].waiting.is_some())
        };
        let (without, _) = run(&own);
        let (with, waiting) = run(&cued);
        assert_ne!(with, without);
        assert!(!waiting);
        let thinking = Actor { thinking: true, ..own.clone() };
        assert_ne!(run(&thinking).0, without);
    }
}
