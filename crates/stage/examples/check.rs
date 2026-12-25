//! Opens the window with two mascots, takes hold of the real mouse and looks at what arrives. `check <picture.png>` also
//! lets the screenshot command of the system make a picture of the screen.

use anone_core::{Actor, Notice, Place, Scene, types::Pin};
use anone_stage::{Event, Frame, Options, Stage, Target, Wishes};
use enigo::{
    Button, Coordinate,
    Direction::{Press, Release},
    Enigo, Mouse, Settings,
};
use std::{
    collections::VecDeque,
    process::Command,
    sync::mpsc,
    time::{Duration, Instant},
};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{ElementState, Event as LoopEvent, WindowEvent},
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
        pin: None,
        thinking: false,
        asleep: false,
        says: None,
        cue: None,
    };
    Scene {
        actors: vec![
            actor(Place::Own, 1, "ポポ"),
            Actor { owner_name: Some("アキ".into()), pin: Some(Pin::PaperPlane), ..actor(Place::Guest, 2, "ミモ") },
        ],
        cushion: None,
        notice: Some(Notice::Invited { host_name: "ナギ".into() }),
    }
}

/// Where the pointer goes, in logical pixels from the top left of the window.
const OWN: (f64, f64) = (247.0, 180.0);
const NOTICE: (f64, f64) = (270.0, 74.0);
const BETWEEN: (f64, f64) = (165.0, 150.0);
const DRAG: (i32, i32) = (-200, -150);

type Step = Box<dyn FnOnce(&mut Enigo, Frame)>;

fn point(frame: Frame, (x, y): (f64, f64)) -> (i32, i32) {
    let units = frame.width / 330.0;
    ((frame.x + x * units).round() as i32, (frame.y + y * units).round() as i32)
}

fn steps(picture: Option<String>) -> VecDeque<Step> {
    let go = |at| -> Step {
        Box::new(move |mouse, frame| {
            let (x, y) = point(frame, at);
            mouse.move_mouse(x, y, Coordinate::Abs).unwrap();
        })
    };
    let button = |direction| -> Step { Box::new(move |mouse, _| mouse.button(Button::Left, direction).unwrap()) };
    let mut steps: VecDeque<Step> = VecDeque::new();
    if let Some(picture) = picture {
        steps.push_back(Box::new(move |_, _| screenshot(&picture)));
    }
    for at in [OWN, NOTICE, BETWEEN] {
        steps.extend([go(at), button(Press), button(Release)]);
    }
    steps.extend([go(OWN), button(Press)]);
    for _ in 0..10 {
        steps.push_back(Box::new(|mouse, _| {
            mouse.move_mouse(DRAG.0 / 10, DRAG.1 / 10, Coordinate::Rel).unwrap();
        }));
    }
    steps.push_back(button(Release));
    steps
}

fn screenshot(to: &str) {
    let mut command = if cfg!(target_os = "macos") {
        let mut command = Command::new("screencapture");
        command.args(["-x", to]);
        command
    } else if cfg!(target_os = "windows") {
        let script = "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
            $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; \
            $p = New-Object System.Drawing.Bitmap $b.Width, $b.Height; \
            [System.Drawing.Graphics]::FromImage($p).CopyFromScreen(0, 0, 0, 0, $p.Size); $p.Save($args[0])";
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-Command", &format!("& {{ {script} }} '{to}'")]);
        command
    } else {
        let mut command = Command::new("import");
        command.args(["-window", "root", to]);
        command
    };
    match command.status() {
        Ok(status) if status.success() => {}
        failed => eprintln!("there is no picture: {failed:?}"),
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
    let mut through = 0;
    let (tell, told) = mpsc::channel();
    #[cfg(feature = "ambit")]
    let catalog = ambit::DEV_CATALOG.into();
    #[cfg(not(feature = "ambit"))]
    let catalog = Default::default();
    let mut stage = Stage::new(Options { catalog, position: None }, move |event| tell.send(event).unwrap()).unwrap();
    let scene = scene();
    let start = stage.window().frame();
    println!("the window is at {start:?} on {:?}", stage.window().areas());

    let mut mouse = Enigo::new(&Settings::default()).unwrap();
    let mut steps = steps(std::env::args().nth(1));
    let mut clicks = Vec::new();
    let mut next = Instant::now() + Duration::from_secs(3);
    let mut tick = Instant::now();
    let mut done = false;
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _ = &behind;
        match event {
            LoopEvent::WindowEvent { event: WindowEvent::MouseInput { state: ElementState::Pressed, .. }, .. } => {
                through += 1
            }
            LoopEvent::UserEvent(()) => {}
            _ => return,
        }
        if Instant::now() >= tick {
            tick = Instant::now() + stage.tick(&scene, Wishes::default()).unwrap_or(Duration::from_secs(1));
        }
        clicks.extend(told.try_iter().filter(|event| *event != Event::Changed));
        let now = Instant::now();
        if now >= next {
            next = now + Duration::from_millis(250);
            match steps.pop_front() {
                Some(step) => step(&mut mouse, stage.window().frame()),
                None if done => {
                    finish(&clicks, through, start, stage.window().frame());
                    *flow = ControlFlow::Exit;
                }
                // Time for the last of it to arrive.
                None => {
                    done = true;
                    next = now + Duration::from_secs(1);
                }
            }
        }
    });
}

fn finish(clicks: &[Event], through: usize, start: Frame, end: Frame) {
    let own = Uuid::from_u128(1 << 120);
    let moved = (end.x - start.x, end.y - start.y);
    println!("clicks: {clicks:?}, through: {through}, moved by {moved:?}");
    let right = clicks == [Event::Click(Target::Mascot(own)), Event::Click(Target::Home)] && through == 1;
    let near = |a: f64, b: i32| (a - f64::from(b)).abs() <= 12.0;
    if !right || !near(moved.0, DRAG.0) || !near(moved.1, DRAG.1) {
        println!("FAIL");
        std::process::exit(1);
    }
    println!("ok");
}
