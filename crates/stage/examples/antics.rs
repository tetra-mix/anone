//! Opens the window with one mascot, or with two, and has them do what they do on the desktop, one after the other:
//! `antics [--two] [name]...`. Without names they do all that fits. What there is to climb on, and where the pointer is, is up to whoever looks.

use anone_core::{Actor, Place, Scene};
use anone_stage::{Options, Stage, Wishes};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use uuid::Uuid;

/// How long to try, before the next one has its turn.
const TRIES: Duration = Duration::from_secs(8);

fn scene(has_guest: bool) -> Scene {
    let actor = |place, id: u128, name: &str| Actor {
        mascot_id: Uuid::from_u128(id << 120),
        place,
        name: name.into(),
        look: None,
        nature: Default::default(),
        owner_name: None,
        leaves_at: None,
        bond: Default::default(),
        fondness: Default::default(),
        loose: false,
        pin: None,
        thinking: false,
        asleep: false,
        mood: None,
        errand: None,
        says: None,
        cue: None,
    };
    let mut actors = vec![actor(Place::Own, 1, "ポポ")];
    if has_guest {
        actors.push(Actor { owner_name: Some("アキ".into()), ..actor(Place::Guest, 2, "ミモ") });
    }
    Scene { actors, ..Scene::default() }
}

fn main() {
    let events = EventLoopBuilder::<()>::with_user_event().build();
    let beat = events.create_proxy();
    std::thread::spawn(move || {
        while beat.send_event(()).is_ok() {
            std::thread::sleep(Duration::from_millis(15));
        }
    });
    #[cfg(feature = "ambit")]
    let catalog = ambit::DEV_CATALOG.into();
    #[cfg(not(feature = "ambit"))]
    let catalog = Default::default();
    let mut stage = Stage::new(Options { catalog, position: None }, |_| {}).unwrap();
    let mut names: VecDeque<String> = std::env::args().skip(1).collect();
    let has_guest = names.front().is_some_and(|name| name == "--two");
    if has_guest {
        names.pop_front();
    }
    let scene = scene(has_guest);
    if names.is_empty() {
        names = Stage::antics().map(String::from).collect();
    }
    let start = Instant::now();
    let (mut tick, mut next, mut since) = (start, start + Duration::from_secs(3), start);
    events.run(move |_, _, flow| {
        *flow = ControlFlow::Wait;
        let now = Instant::now();
        if now >= tick {
            tick = now + stage.tick(&scene, Wishes::default()).unwrap_or(Duration::from_secs(1));
        }
        stage.moved();
        if now < next {
            return;
        }
        next = now + Duration::from_millis(250);
        if stage.is_out() {
            since = now;
            return;
        }
        let Some(name) = names.front() else {
            *flow = ControlFlow::Exit;
            return;
        };
        let begins = stage.begin_antic(name);
        if begins || now >= since + TRIES {
            println!("{:6.1} {name}{}", start.elapsed().as_secs_f32(), if begins { "" } else { ": it does not fit" });
            (names, since) = (names.split_off(1), now);
        }
    });
}
