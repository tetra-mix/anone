//! Looks at a real window, to try it out on a PC: `cargo run -p anone-sense --example look`. It lists the apps with a window. With the
//! id of one behind it, and with the file of the model for pictures behind that if it is to use them, it waits until that app is at the
//! front, shows the two seconds, looks, and says how much there was to read and what it has found. It writes nothing down.

use anone_mind::model::Stop;
use anone_sense::{About, Clip, Judge, Observer, Permits, Reader, Wits, can_be_allowed, system};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

/// It only counts what there is to read.
struct Counts;

impl Reader for Counts {
    fn ready(&mut self) -> bool {
        true
    }

    fn read(&mut self, text: &str, _: &Stop) -> About {
        println!("{} letters to read.", text.chars().count());
        About::Nothing
    }
}

fn main() {
    let Some(mut eyes) = system::eyes() else { return println!("It cannot look at windows on this system.") };
    let Some(id) = std::env::args().nth(1) else {
        for window in eyes.windows() {
            let note = if can_be_allowed(&window.app) { "" } else { "  (is never looked at)" };
            println!("{}  {}{note}", window.app.id, window.app.name);
        }
        return;
    };
    if !system::may_read() {
        system::ask_to_read();
        return println!("Allow it in the settings of the system, and start it again.");
    }
    let mut clip = std::env::args().nth(2).map(|file| Clip::new(file.into()));
    if clip.is_some() && !system::may_see() {
        system::ask_to_see();
        return println!("Allow it to take pictures in the settings of the system, and start it again.");
    }
    let Some(window) = eyes.windows().into_iter().find(|window| window.app.id == id) else {
        return println!("It has no window.");
    };
    let permits = Permits::new(true, []);
    if let Err(why) = permits.allow(&window.app) {
        return println!("{why}");
    }
    println!("Bring it to the front.");
    while !eyes.windows().first().is_some_and(|front| front.app.id == id) {
        sleep(Duration::from_millis(200));
    }
    let front = eyes.windows().remove(0);
    let mut observer = Observer::new(permits);
    observer.begin(&front, Instant::now()).expect("it is allowed");
    observer.arrived(Instant::now());
    println!("About to look ...");
    let job = loop {
        match observer.job(Instant::now()) {
            Some(job) => break job,
            None => sleep(Duration::from_millis(50)),
        }
    };
    let began = Instant::now();
    let answer = job
        .run(&mut *eyes, Wits { reader: Some(&mut Counts), judge: clip.as_mut().map(|clip| clip as &mut dyn Judge) });
    let took = began.elapsed();
    match observer.take(answer).expect("nothing has stopped it") {
        Ok(found) => match found.and_then(|found| found.event("あなた", 0)) {
            Some(event) => println!("{}", event.fact),
            None => println!("It does not know what that is."),
        },
        Err(why) => println!("Nothing: {why}."),
    }
    println!("{} ms", took.as_millis());
}
