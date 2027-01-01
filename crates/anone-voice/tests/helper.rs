//! With this test itself as the process of the model, and something very simple in the place of a model.

use anone_mind::model::{Limits, Model, ModelError, Prompt, Stop};
use anone_voice::{Ask, Engine, Helper, Line, Rank, Timing, serve_with};
use std::{
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const LOG: &str = "ANONE_TEST_LOG";

struct Fake;

impl Engine for Fake {
    fn complete(&mut self, ask: &Ask, go_on: &dyn Fn() -> Result<(), ModelError>) -> Result<String, ModelError> {
        match ask.prompt.as_str() {
            "abort" => std::process::abort(),
            "hang" => loop {
                thread::sleep(Duration::from_secs(1));
            },
            "slow" => loop {
                go_on()?;
                thread::sleep(Duration::from_millis(5));
            },
            "nap" => thread::sleep(Duration::from_millis(300)),
            _ => {}
        }
        Ok(format!("{}!", ask.prompt))
    }
}

/// Not a test, but what the others start.
#[test]
fn child() {
    let Some(log) = std::env::var_os(LOG) else { return };
    use std::io::Write;
    let _ =
        writeln!(std::fs::OpenOptions::new().append(true).create(true).open(log).unwrap(), "{}", std::process::id());
    serve_with(|| Some(Fake));
}

struct Setup {
    helper: Helper,
    log: PathBuf,
}

impl Setup {
    fn new(name: &str, timing: Timing) -> Self {
        let log = std::env::temp_dir().join(format!("anone-voice-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&log);
        let file = log.clone();
        let command = move || {
            let mut command = Command::new(std::env::current_exe().unwrap());
            command.args(["--exact", "child", "--nocapture"]).env(LOG, &file);
            command
        };
        Self { helper: Helper::with(command, timing), log }
    }

    fn starts(&self) -> usize {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().count()
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.log);
    }
}

fn ask(line: &mut Line, what: &str, within_ms: u64) -> Result<String, ModelError> {
    ask_until(line, what, within_ms, &Stop::default())
}

fn ask_until(line: &mut Line, what: &str, within_ms: u64, stop: &Stop) -> Result<String, ModelError> {
    let within = Duration::from_millis(within_ms);
    let limits = Limits { tokens: 10, within, grammar: None, seed: 1, temperature: 0.0 };
    line.complete(&Prompt::new(what), &limits, stop)
}

const LONG: u64 = 20_000;

#[test]
fn it_starts_when_it_is_asked_and_ends_when_nobody_does() {
    let timing = Timing { idle: Duration::from_millis(200), ..Timing::default() };
    let setup = Setup::new("idle", timing);
    let mut line = setup.helper.line(Rank::Chat);
    assert_eq!((setup.starts(), setup.helper.is_ready()), (0, false));
    assert_eq!(ask(&mut line, "a", LONG), Ok("a!".into()));
    assert_eq!(ask(&mut line, "b", LONG), Ok("b!".into()));
    assert_eq!((setup.starts(), setup.helper.is_ready()), (1, true));
    until(|| !setup.helper.is_ready());
    assert_eq!(ask(&mut line, "c", LONG), Ok("c!".into()));
    assert_eq!(setup.starts(), 2);
}

#[test]
fn it_can_get_ready_before_it_is_asked() {
    let setup = Setup::new("warm", Timing::default());
    setup.helper.warm_up();
    until(|| setup.helper.is_ready());
    assert_eq!(ask(&mut setup.helper.line(Rank::Chat), "a", LONG), Ok("a!".into()));
    assert_eq!(setup.starts(), 1);
}

#[test]
fn a_crash_takes_nothing_along_and_it_rests_before_the_next_start() {
    let timing = Timing { rest: Duration::from_millis(600), ..Timing::default() };
    let setup = Setup::new("crash", timing);
    let mut line = setup.helper.line(Rank::Chat);
    assert_eq!(ask(&mut line, "abort", LONG), Err(ModelError::Failed));
    let before = Instant::now();
    assert_eq!(ask(&mut line, "a", LONG), Err(ModelError::Failed), "it rests");
    assert!(before.elapsed() < Duration::from_millis(500));
    thread::sleep(Duration::from_millis(700));
    assert_eq!(ask(&mut line, "a", LONG), Ok("a!".into()));
    assert_eq!(setup.starts(), 2);
}

#[test]
fn it_does_not_wait_for_what_takes_too_long() {
    let timing = Timing { stuck: Duration::from_millis(200), rest: Duration::ZERO, ..Timing::default() };
    let setup = Setup::new("late", timing);
    let mut line = setup.helper.line(Rank::Chat);
    assert_eq!(ask(&mut line, "a", LONG), Ok("a!".into()));
    assert_eq!(ask(&mut line, "slow", 100), Err(ModelError::Late));
    assert_eq!(ask(&mut line, "b", LONG), Ok("b!".into()), "the same process goes on");
    assert_eq!(setup.starts(), 1);

    let stop = Stop::default();
    let other = stop.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        other.stop();
    });
    assert_eq!(ask_until(&mut line, "slow", LONG, &stop), Err(ModelError::Stopped));

    // One that does not listen any more is replaced.
    assert_eq!(ask(&mut line, "hang", 100), Err(ModelError::Late));
    assert_eq!(ask(&mut line, "c", LONG), Err(ModelError::Failed));
    assert_eq!(ask(&mut line, "d", LONG), Ok("d!".into()));
    assert_eq!(setup.starts(), 2);
}

#[test]
fn the_person_comes_first_and_only_a_few_wait() {
    let setup = Setup::new("order", Timing::default());
    assert_eq!(ask(&mut setup.helper.line(Rank::Chat), "a", LONG), Ok("a!".into()));
    let (send, done) = std::sync::mpsc::channel();
    let begin = |rank, what: &'static str| {
        let (mut line, send) = (setup.helper.line(rank), send.clone());
        thread::spawn(move || send.send((what, ask(&mut line, what, LONG).is_ok())));
        thread::sleep(Duration::from_millis(30));
    };
    begin(Rank::Thought, "nap");
    for thought in ["t1", "t2", "t3", "t4"] {
        begin(Rank::Thought, thought);
    }
    begin(Rank::Thought, "t5");
    begin(Rank::Person, "p");
    let order: Vec<_> = (0..7).map(|_| done.recv_timeout(Duration::from_secs(20)).unwrap()).collect();
    let did: Vec<_> = order.iter().filter(|(_, did)| *did).map(|(what, _)| *what).collect();
    let not: Vec<_> = order.iter().filter(|(_, did)| !*did).map(|(what, _)| *what).collect();
    assert_eq!(not, ["t5", "t4"], "there is no room, and then it makes room");
    assert_eq!(did[..2], ["nap", "p"]);
    assert_eq!(did.len(), 5);
}

#[test]
fn without_it_there_is_no_model() {
    let setup = Setup::new("gone", Timing::default());
    let mut line = setup.helper.line(Rank::Chat);
    drop(setup);
    assert_eq!(ask(&mut line, "a", LONG), Err(ModelError::Missing));
}

fn until(is_so: impl Fn() -> bool) {
    let since = Instant::now();
    while !is_so() {
        assert!(since.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(10));
    }
}
