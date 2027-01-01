use crate::{
    body::{Body, Face},
    director::things::Prop,
    gesture::{Gesture, Reaction},
};
use ambit::{Error, Rect, Renderer, Result, Shadow};
use anone_behavior::Thing;
use anone_core::{
    Actor, Place, Scene,
    types::{CHARACTER, Look},
};
use std::time::{Duration, Instant};
use uuid::Uuid;

const FIRST_LOOK: &str =
    r#"{"version":2,"characterId":"human-v1","parts":{},"morphs":{},"materials":{},"accessories":{}}"#;
/// How long a motion may wait for the one before it to end. Later it would no longer fit what happened.
const PLAY_WAITS: Duration = Duration::from_secs(2);

/// Those of human-v1 that are held, and both of its lids. After them come those of [`Face::ALL`].
const EXPRESSIONS: [&str; 6] = ["surprise", "worry", "smile", "eyelids", "blush", "munch"];
const HELD: usize = EXPRESSIONS.len() + Face::ALL.len();
/// Less than this is nothing, and lets the face do something else.
const FAINT: f64 = 0.02;

/// The mascots on show, as the renderer knows them.
pub struct Cast {
    renderer: Renderer,
    members: Vec<Member>,
    /// The things that have been brought so far. None could not be, and they do without it.
    things: Vec<(u64, Option<Held>)>,
    /// What each of them casts.
    shade: Shadow,
}

/// How a thing was last turned, leaned and pressed, and what it cast.
type Held = ((f32, f32), (f64, f64), Shadow);

struct Member {
    place: Place,
    mascot: Uuid,
    look: Option<Look>,
    thinking: bool,
    activity: &'static str,
    reduced_motion: bool,
    face: (f32, f32),
    bend: (f64, f64),
    shadow: Shadow,
    /// How strong each expression is held.
    held: [Option<f64>; HELD],
    gestures: bool,
    /// What has not started yet, and until when it may.
    waiting: Option<(Gesture, Instant)>,
}

/// The number of an actor. There is one for each place, so that a mascot that follows another takes it over.
fn number(place: Place) -> u64 {
    match place {
        Place::Own => 1,
        Place::Guest => 2,
    }
}

/// There is one for each thing in each seat, after those of the mascots.
fn number_of(prop: &Prop) -> u64 {
    10 + 4 * prop.seat as u64 + prop.thing as u64
}

/// As the catalog calls it.
fn name(thing: Thing) -> &'static str {
    match thing {
        Thing::Ball => "ball",
        Thing::Book => "book",
        Thing::Computer => "laptop",
        Thing::Magnifier => "magnifier",
    }
}

impl Cast {
    pub fn new(renderer: Renderer) -> Self {
        Self { renderer, members: Vec::new(), things: Vec::new(), shade: Shadow::default() }
    }

    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    /// Makes the cast that of `scene`. The same scene again changes nothing.
    pub fn set(&mut self, scene: &Scene, reduced_motion: bool) -> Result {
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
            if member.look != actor.look {
                let preset = actor.look.as_ref().map_or_else(|| FIRST_LOOK.into(), Look::preset);
                match renderer.dress(number, &preset) {
                    // This app may be older than the look. The mascot is still the same one.
                    Err(Error::Refused(why) | Error::Unsupported(why)) => eprintln!("a look cannot be shown: {why}"),
                    result => result?,
                }
                member.look.clone_from(&actor.look);
            }
            if member.reduced_motion != reduced_motion {
                renderer.set_reduced_motion(number, reduced_motion)?;
                member.reduced_motion = reduced_motion;
            }
            member.thinking = actor.thinking;
        }
        Ok(())
    }

    /// Lets a mascot do something, as soon as it can.
    pub fn play(&mut self, place: Place, gesture: Gesture, now: Instant) {
        if let Some(member) = self.members.iter_mut().find(|m| m.place == place) {
            member.waiting = Some((gesture, now + PLAY_WAITS));
        }
    }

    /// Turns a mascot, in degrees to the right of the picture and down, and closes its eyes or opens them. Again and again
    /// the same changes nothing.
    pub fn pose(&mut self, place: Place, face: (f32, f32), dozes: bool) -> Result {
        let Some(member) = self.members.iter_mut().find(|m| m.place == place) else { return Ok(()) };
        if member.face != face {
            self.renderer.face(number(place), face.0.into(), face.1.into())?;
            member.face = face;
        }
        let activity = match (member.thinking, dozes) {
            (true, _) => "Thinking",
            (false, true) => "Paused",
            (false, false) => "None",
        };
        if member.activity != activity {
            self.renderer.set_activity(number(place), activity)?;
            member.activity = activity;
        }
        Ok(())
    }

    /// Bends a mascot as its body gives way, and holds its face. With `at_ease` it does something of its own now and then.
    pub fn bend(&mut self, place: Place, body: &Body, at_ease: bool) -> Result {
        let Some(member) = self.members.iter_mut().find(|m| m.place == place) else { return Ok(()) };
        let number = number(place);
        let bend = (body.roll(), body.stretch());
        if member.bend != bend {
            self.renderer.bend(number, bend.0, bend.1)?;
            member.bend = bend;
        }
        for ((name, weight), held) in expressions(body).zip(&mut member.held) {
            if *held != weight {
                match self.renderer.express(number, name, weight) {
                    // The parts it wears have no such face.
                    Ok(()) | Err(Error::Unsupported(_)) => *held = weight,
                    Err(error) => return Err(error),
                }
            }
        }
        if member.gestures != at_ease {
            self.renderer.set_gestures(number, at_ease)?;
            member.gestures = at_ease;
        }
        Ok(())
    }

    /// Has a mascot cast a shadow, until it is told otherwise.
    pub fn shade(&mut self, place: Place, shadow: Shadow) -> Result {
        let Some(member) = self.members.iter_mut().find(|m| m.place == place) else { return Ok(()) };
        if member.shadow != shadow {
            self.renderer.cast(number(place), &shadow)?;
            member.shadow = shadow;
        }
        Ok(())
    }

    /// The same for all that they have.
    pub fn shade_things(&mut self, shadow: Shadow) {
        self.shade = shadow;
    }

    /// Gets something ready to be drawn, and says whether it can be.
    fn bring(&mut self, prop: &Prop) -> Result<bool> {
        let number = number_of(prop);
        let index = match self.things.iter().position(|(known, _)| *known == number) {
            Some(index) => index,
            None => {
                let loaded = self.renderer.load(number, name(prop.thing));
                let held = match loaded.and_then(|()| self.renderer.set_gestures(number, false)) {
                    Ok(()) => Some(((0.0, 0.0), (0.0, 1.0), Shadow::default())),
                    Err(error) => {
                        eprintln!("a thing cannot be shown: {error}");
                        None
                    }
                };
                self.things.push((number, held));
                self.things.len() - 1
            }
        };
        let Some((face, bend, shadow)) = &mut self.things[index].1 else { return Ok(false) };
        if *face != prop.face {
            self.renderer.face(number, prop.face.0.into(), prop.face.1.into())?;
            *face = prop.face;
        }
        if *bend != (prop.roll, prop.stretch) {
            self.renderer.bend(number, prop.roll, prop.stretch)?;
            *bend = (prop.roll, prop.stretch);
        }
        if *shadow != self.shade {
            self.renderer.cast(number, &self.shade)?;
            *shadow = self.shade;
        }
        Ok(true)
    }

    /// Whether it could be drawn the last time.
    pub fn has(&self, prop: &Prop) -> bool {
        self.things.iter().any(|(number, held)| *number == number_of(prop) && held.is_some())
    }

    /// Moves everyone on and draws them, the own mascot in front of the guest, and what they have before both.
    pub fn draw(
        &mut self,
        place: impl Fn(Place) -> Rect,
        props: &[(Prop, Rect)],
        step: Duration,
        now: Instant,
    ) -> Result {
        for member in &mut self.members {
            // It may have waited where nothing was drawn.
            member.waiting.take_if(|(_, until)| now >= *until);
            let Some((gesture, until)) = member.waiting else { continue };
            let number = number(member.place);
            let result = match gesture {
                Gesture::Plays(motion) => self.renderer.play(number, motion),
                Gesture::Reacts(reaction, strength) => self.renderer.react(number, felt(reaction), strength.into()),
            };
            match result {
                Err(Error::Blocked) if now < until => {}
                // The parts it wears may not be able to show it.
                Ok(()) | Err(Error::Blocked | Error::Unsupported(_)) => member.waiting = None,
                Err(error) => return Err(error),
            }
        }
        let mut placements: Vec<_> = self.members.iter().map(|m| (number(m.place), place(m.place))).collect();
        placements.sort_by_key(|(number, _)| std::cmp::Reverse(*number));
        for (prop, rect) in props {
            if self.bring(prop)? {
                placements.push((number_of(prop), *rect));
            }
        }
        self.renderer.frame(&placements, step)
    }
}

/// What the face of a body shows, and how strongly. None lets go of it.
pub fn expressions(body: &Body) -> impl Iterator<Item = (&'static str, Option<f64>)> {
    let weights = [body.surprise(), body.worry(), body.smile(), body.lids(), body.blush(), body.munch()];
    let all = EXPRESSIONS.into_iter().zip(weights).chain(Face::ALL.map(expression).into_iter().zip(body.faces()));
    all.map(|(name, weight)| (name, (weight > FAINT).then_some(weight.min(1.0))))
}

/// As human-v1 calls it.
pub fn expression(face: Face) -> &'static str {
    match face {
        Face::Sparkle => "sparkle",
        Face::Proud => "proud",
        Face::Scared => "scared",
        Face::Sly => "sly",
        Face::Drowsy => "drowsy",
        Face::Pout => "pout",
        Face::Flat => "flat",
        Face::Teary => "teary",
        Face::Yawn => "yawn",
    }
}

fn felt(reaction: Reaction) -> ambit::Reaction {
    match reaction {
        Reaction::Enjoy => ambit::Reaction::Enjoy,
        Reaction::Notice => ambit::Reaction::Notice,
        Reaction::Dislike => ambit::Reaction::Dislike,
        Reaction::Ask => ambit::Reaction::Ask,
        Reaction::Wonder => ambit::Reaction::Wonder,
        Reaction::Relax => ambit::Reaction::Relax,
    }
}

impl Member {
    fn new(actor: &Actor) -> Self {
        Self {
            place: actor.place,
            mascot: actor.mascot_id,
            look: None,
            thinking: false,
            activity: "None",
            reduced_motion: false,
            face: (0.0, 0.0),
            bend: (0.0, 1.0),
            shadow: Shadow::default(),
            held: [None; HELD],
            gestures: true,
            waiting: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambit::{DEV_CATALOG, Surface};
    use anone_core::types::{Accessory, Material};
    use std::path::Path;

    const STEP: Duration = Duration::from_millis(33);

    fn actor(place: Place, mascot: u128) -> Actor {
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
            cue: None,
        }
    }

    fn at(place: Place) -> Rect {
        Rect { x: if place == Place::Own { 100 } else { 0 }, y: 0, width: 100, height: 100 }
    }

    struct Show {
        cast: Cast,
        props: Vec<(Prop, Rect)>,
        now: Instant,
    }

    impl Show {
        fn new() -> Self {
            let surface = Surface::offscreen(200, 100).unwrap();
            let cast = Cast::new(Renderer::new(surface, Path::new(DEV_CATALOG)).unwrap());
            Self { cast, props: Vec::new(), now: Instant::now() }
        }

        fn frames(&mut self, actors: &[Actor], count: usize) -> Vec<u8> {
            let scene = Scene { actors: actors.to_vec(), ..Scene::default() };
            for _ in 0..count {
                self.now += STEP;
                self.cast.set(&scene, false).unwrap();
                self.cast.draw(at, &self.props, STEP, self.now).unwrap();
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
        // What they have is drawn where it is, also when nobody is behind it, and goes again.
        for (seat, thing) in [Thing::Ball, Thing::Book, Thing::Computer, Thing::Magnifier].into_iter().enumerate() {
            let prop =
                Prop { thing, seat: seat % 3, at: (0.0, 0.0), side: 60.0, face: (0.0, 5.0), roll: 8.0, stretch: 0.9 };
            show.props = vec![(prop, Rect { x: 20, y: 20, width: 60, height: 60 })];
            let shown = show.frames(&[], 1);
            assert!(seen(&shown, Place::Guest) && !seen(&shown, Place::Own), "{thing:?}");
        }
        show.props.clear();
        assert!(show.frames(&[], 1).iter().all(|&byte| byte == 0));
        drop(show);

        // The same time has passed for all of these, so only what was asked for makes a difference.
        let run = |actor: &Actor, ask: &dyn Fn(&mut Cast, Instant)| {
            let mut show = Show::new();
            let actors = std::slice::from_ref(actor);
            show.frames(actors, 1);
            ask(&mut show.cast, show.now);
            (show.frames(actors, 15), show.cast.members[0].waiting.is_some())
        };
        let (without, _) = run(&own, &|_, _| {});
        let (nods, waiting) = run(&own, &|cast, now| cast.play(Place::Own, "SlowNod".into(), now));
        assert_ne!(nods, without);
        assert!(!waiting);
        // What it feels looks like the motion that suits it.
        let feels = |gesture: Gesture| run(&own, &|cast, now| cast.play(Place::Own, gesture, now)).0;
        for (reaction, strength, motion) in [
            (Reaction::Enjoy, 0.59, "EyeSmile"),
            (Reaction::Enjoy, 0.6, "PerkLittleHop"),
            (Reaction::Notice, 1.0, "DoubleBlink"),
            (Reaction::Dislike, 1.0, "LittleShiver"),
            (Reaction::Ask, 0.0, "PerkLittleHop"),
            (Reaction::Wonder, 1.0, "CuriousTilt"),
            (Reaction::Relax, 1.0, "SquishAndStretch"),
        ] {
            assert!(feels(Gesture::Reacts(reaction, strength)) == feels(motion.into()), "{motion}");
        }
        let (turned, _) = run(&own, &|cast, _| cast.pose(Place::Own, (-30.0, 0.0), false).unwrap());
        assert_ne!(turned, without);
        let (dozing, _) = run(&own, &|cast, _| cast.pose(Place::Own, (0.0, 0.0), true).unwrap());
        assert_ne!(dozing, without);
        let look = |hair: &str| Look {
            version: 2,
            character_id: CHARACTER.into(),
            parts: [("hair".into(), Some(hair.into()))].into(),
            morphs: [("faceWidth".into(), 0.4)].into(),
            materials: [("hair".into(), Material { color: "#8567b8".into() })].into(),
            accessories: Default::default(),
        };
        let bob = Actor { look: Some(look("hair-bob@1")), ..own.clone() };
        let (dressed, _) = run(&bob, &|_, _| {});
        assert!(dressed != without);
        // It can be changed and taken off again, and one that this app does not know leaves the mascot as it was.
        let mut show = Show::new();
        let changes = [None, Some(look("hair-bob@1")), Some(look("hair-of-tomorrow@1")), None];
        let seen = changes.map(|look| show.frames(&[Actor { look, ..own.clone() }], 1));
        assert!(seen[0] != seen[1]);
        drop(show);
        let unknown = Actor { look: Some(look("hair-of-tomorrow@1")), ..own.clone() };
        assert_eq!(run(&unknown, &|_, _| {}).0, without);
        // An accessory shows, in the color that was chosen for it, and one of tomorrow does not.
        let wears = |asset: &str, color: Option<&str>| {
            let materials = color.map(|color| ("Main".into(), Material { color: color.into() })).into_iter().collect();
            let accessories = [("headwear".into(), Accessory { asset: asset.into(), materials })].into();
            let actor = Actor { look: Some(Look { accessories, ..look("hair-bob@1") }), ..own.clone() };
            run(&actor, &|_, _| {}).0
        };
        let (red, green) = (wears("beanie", None), wears("beanie", Some("#7cb56b")));
        assert!(red != dressed && green != dressed && red != green);
        assert_eq!(wears("hat-of-tomorrow", None), without);
        let thinking = Actor { thinking: true, ..own.clone() };
        assert_ne!(run(&thinking, &|cast, _| cast.pose(Place::Own, (0.0, 0.0), true).unwrap()).0, dozing);
    }
}
