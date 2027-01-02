//! Opens the window with two mascots, takes hold of the real mouse and looks at what arrives. `check <picture.png>` also
//! lets the screenshot command of the system make a picture of the screen.

use anone_core::{Actor, Place, Scene};
use anone_stage::{Options, Size, Stage, Wishes};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::mpsc,
    time::{Duration, Instant},
};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::Event as LoopEvent,
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use uuid::Uuid;

fn scene() -> Scene {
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
    Scene {
        actors: vec![
            actor(Place::Own, 1, "ポポ"),
            Actor { owner_name: Some("アキ".into()), ..actor(Place::Guest, 2, "ミモ") },
        ],
        ..Scene::default()
    }
}

fn main() {
    let events = EventLoopBuilder::<()>::with_user_event().build();
    let beat = events.create_proxy();
    std::thread::spawn(move || {
        while beat.send_event(()).is_ok() {
            std::thread::sleep(Duration::from_millis(15));
        }
    });
    // Shows what is to be seen through the window, and counts the clicks that go through it.
    let behind = WindowBuilder::new()
        .with_title("behind")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(2000.0, 1200.0))
        .with_position(LogicalPosition::new(0.0, 0.0))
        .build(&events)
        .unwrap();
    let mut through: u32 = 0;
    let (tell, told) = mpsc::channel();
    #[cfg(feature = "ambit")]
    let catalog = ambit::DEV_CATALOG.into();
    #[cfg(not(feature = "ambit"))]
    let catalog = Default::default();
    let size = std::env::args().nth(2).map_or(Size::default(), |size| Size::from(size.parse::<f64>().unwrap()));
    let mut stage =
        Stage::new(Options { catalog, position: None, size }, move |event| tell.send(event).unwrap()).unwrap();
    let scene = Rc::new(RefCell::new(scene()));
    let start = stage.window().frame();
    println!("the window is at {start:?} on {:?}", stage.window().areas());

    let (pool, minutes) = (std::env::args().nth(1).as_deref() == Some("pool"), std::env::args().nth(3).unwrap().parse::<u64>().unwrap());
    let scene = scene.clone();
    let _ = (&mut through, &told);
    let end = Instant::now() + Duration::from_secs(minutes * 60);
    let mut ticks = 0u64;
    let mut tick = Instant::now();
    let mut report = Instant::now();
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _ = &behind;
        if !matches!(event, LoopEvent::UserEvent(())) { return }
        let now = Instant::now();
        if now >= tick {
            ticks += 1;
            let mut go = || stage.tick(&scene.borrow(), Wishes { size, ..Wishes::default() });
            #[cfg(target_os = "macos")]
            let pause = if pool { objc2::rc::autoreleasepool(|_| go()) } else { go() };
            #[cfg(not(target_os = "macos"))]
            let pause = { let _ = pool; go() };
            tick = Instant::now() + pause.unwrap_or(Duration::from_secs(1));
            stage.moved();
            for _ in told.try_iter() {}
            if let Some(t) = stage.trouble() { println!("trouble: {t}") }
        }
        if now >= report {
            report = now + Duration::from_secs(60);
            println!("ticks {ticks}, simple: {}", stage.has_given_up());
        }
        if now >= end { *flow = ControlFlow::Exit }
    });
}
