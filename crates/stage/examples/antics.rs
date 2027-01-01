//! Opens the window with one mascot, or with two, and has them do what they do on the desktop, one after the other:
//! `antics [--two] [name]...`, or `antics --look <window>` to have it look at a window. Without names they do all that fits. What there is to climb on, and where the pointer is, is up to whoever looks.

use anone_core::{Actor, Place, Scene};
use anone_stage::{Frame, Look, Options, Size, Stage, Wishes};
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
    let mut stage = Stage::new(Options { catalog, position: None, size: Size::default() }, |_| {}).unwrap();
    let mut names: VecDeque<String> = std::env::args().skip(1).collect();
    let has_guest = names.front().is_some_and(|name| name == "--two");
    if has_guest {
        names.pop_front();
    }
    let scene = scene(has_guest);
    let frame = Frame { x: 300.0, y: 300.0, width: 400.0, height: 300.0 };
    let window = names.iter().position(|name| name == "--look").and_then(|at| names.get(at + 1)?.parse().ok());
    let look = window.map(|window| Look { window, frame });
    let (mut shown, mut is_over) = (None, false);
    if names.is_empty() {
        names = Stage::antics().map(String::from).collect();
    }
    let start = Instant::now();
    let (mut tick, mut next, mut since) = (start, start + Duration::from_secs(3), start);
    events.run(move |_, _, flow| {
        *flow = ControlFlow::Wait;
        let now = Instant::now();
        if now >= tick {
            let look = look.filter(|_| now >= start + Duration::from_secs(3) && !is_over);
            tick = now + stage.tick(&scene, Wishes { look, ..Wishes::default() }).unwrap_or(Duration::from_secs(1));
        }
        stage.moved();
        if look.is_some() {
            if stage.shows_look().is_some() && shown.is_none() {
                println!("{:6.1} it is there", start.elapsed().as_secs_f32());
                shown = Some(now);
            }
            is_over = shown.is_some_and(|at| now >= at + Duration::from_secs(6));
            if is_over && !stage.is_out() {
                println!("{:6.1} it is home", start.elapsed().as_secs_f32());
                *flow = ControlFlow::Exit;
            }
            return;
        }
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
