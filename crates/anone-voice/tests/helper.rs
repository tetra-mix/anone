//! With this test itself as the process of the model, and something very simple in the place of a model.

use anone_mind::model::{Limits, Model, ModelError, Prompt, Stop};
use anone_voice::{Ask, Engine, Helper, Line, Rank, Timing, serve_with};
#[cfg(unix)]
use std::process::Stdio;
use std::{
    fs::OpenOptions,
    io::Write,
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const LOG: &str = "ANONE_TEST_LOG";

struct Fake;

/// What the process does, one line each.
fn note(what: &str) {
    let log = std::env::var_os(LOG).unwrap();
    writeln!(OpenOptions::new().append(true).create(true).open(log).unwrap(), "{what}").unwrap();
}

impl Engine for Fake {
    fn complete(&mut self, ask: &Ask, go_on: &dyn Fn() -> Result<(), ModelError>) -> Result<String, ModelError> {
        note(&ask.prompt);
        match ask.prompt.as_str() {
            "abort" => std::process::abort(),
            "hang" => loop {
                thread::sleep(Duration::from_secs(1));
            },
            "slow" => loop {
                go_on()?;
                thread::sleep(Duration::from_millis(5));
            },
            _ => Ok(format!("{}!", ask.prompt)),
        }
    }
}

/// As llama.cpp does on a Mac when its parts are cleaned up while a model is open.
#[cfg(unix)]
extern "C" fn cleans_up() {
    std::process::abort();
}

/// Not a test, but what the others start.
#[test]
fn child() {
    if std::env::var_os(LOG).is_some() {
        note("start");
        #[cfg(unix)]
        // SAFETY: the function takes nothing and never returns.
        unsafe {
            libc::atexit(cleans_up);
        }
        serve_with(|| Some(Fake));
    }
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

    fn did(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(String::from).collect()
    }

    fn starts(&self) -> usize {
        self.did().iter().filter(|what| *what == "start").count()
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
    let timing = Timing { idle: Duration::from_secs(1), ..Timing::default() };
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
#[cfg(unix)]
fn it_ends_without_a_crash() {
    let setup = Setup::new("end", Timing::default());
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", "child", "--nocapture"]).env(LOG, &setup.log);
    // There is nothing to read, as when the app has let go of it.
    let status = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap();
    assert!(status.success(), "{status}");
    assert_eq!(setup.starts(), 1);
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
    let timing = Timing { rest: Duration::from_millis(1_500), ..Timing::default() };
    let setup = Setup::new("crash", timing);
    let mut line = setup.helper.line(Rank::Chat);
    assert_eq!(ask(&mut line, "abort", LONG), Err(ModelError::Failed));
    assert_eq!(ask(&mut line, "a", LONG), Err(ModelError::Failed), "it rests");
    assert_eq!(setup.starts(), 1);
    thread::sleep(Duration::from_millis(1_600));
    assert_eq!(ask(&mut line, "a", LONG), Ok("a!".into()));
    assert_eq!(setup.starts(), 2);
}

#[test]
fn it_does_not_wait_for_what_takes_too_long() {
    let timing = Timing { stuck: Duration::from_secs(1), rest: Duration::ZERO, ..Timing::default() };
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
    let stop = Stop::default();
    let begin = |rank, what: &'static str, stop: &Stop| {
        let (mut line, stop) = (setup.helper.line(rank), stop.clone());
        thread::spawn(move || ask_until(&mut line, what, LONG, &stop))
    };
    // It is at this one until all of them are there.
    let first = begin(Rank::Thought, "slow", &stop);
    until(|| setup.did().contains(&"slow".into()));
    let mut thoughts = Vec::new();
    for (i, what) in ["t1", "t2", "t3", "t4"].into_iter().enumerate() {
        thoughts.push(begin(Rank::Thought, what, &Stop::default()));
        until(|| setup.helper.waiting() == i + 1);
    }
    assert_eq!(ask(&mut setup.helper.line(Rank::Thought), "t5", LONG), Err(ModelError::Late), "there is no room");
    let person = begin(Rank::Person, "p", &Stop::default());
    assert_eq!(thoughts.pop().unwrap().join().unwrap(), Err(ModelError::Late), "t4 makes room");
    stop.stop();
    assert_eq!(first.join().unwrap(), Err(ModelError::Stopped));
    assert_eq!(person.join().unwrap(), Ok("p!".into()));
    assert!(thoughts.into_iter().all(|thought| thought.join().unwrap().is_ok()));
    assert_eq!(setup.did(), ["start", "slow", "p", "t1", "t2", "t3"]);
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
