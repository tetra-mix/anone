//! The side of the app. One thread minds the process of the model: it starts it when there is something to ask, and ends it when
//! there was nothing for a while, which gives all of the memory back.

use crate::{
    FLAG, READER_FLAG,
    wire::{Ask, FromModel, ToModel},
};
use anone_mind::model::{Limits, Model, ModelError, Prompt, Stop};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

const MOST_WAITING: usize = 4;
/// How often it looks whether anyone still waits.
const LOOK: Duration = Duration::from_millis(20);
const LONGEST_REST: Duration = Duration::from_secs(3_600);

/// Who comes first when several want something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// What can wait, such as what to do next.
    Thought,
    /// Between two mascots.
    Chat,
    /// The person has said something.
    Person,
}

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// Without anything to do for so long, the process ends.
    pub idle: Duration,
    /// It does not begin again for so long after a crash, and for twice as long after the next.
    pub rest: Duration,
    /// To read the file of the model.
    pub start: Duration,
    /// To let go of something that it was told to stop.
    pub stuck: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            idle: Duration::from_secs(300),
            rest: Duration::from_secs(60),
            start: Duration::from_secs(60),
            stuck: Duration::from_secs(10),
        }
    }
}

/// The process of the model, for as long as this is there.
pub struct Helper {
    desk: Arc<Desk>,
}

/// One way to ask it. There can be as many as needed.
#[derive(Clone)]
pub struct Line {
    desk: Arc<Desk>,
    rank: Rank,
}

#[derive(Default)]
struct Desk {
    waiting: Mutex<Waiting>,
    wakes: Condvar,
    is_ready: AtomicBool,
}

#[derive(Default)]
struct Waiting {
    jobs: Vec<Job>,
    warms_up: bool,
    is_closed: bool,
}

struct Job {
    rank: Rank,
    ask: Ask,
    until: Instant,
    stop: Stop,
    answer: SyncSender<Result<String, ModelError>>,
}

impl Helper {
    /// With this app itself as the process. It has to call `serve` when it is started with [`FLAG`].
    pub fn new(model: &Path) -> std::io::Result<Self> {
        Self::with_flag(FLAG, model)
    }

    /// The same for a model that finds what a text means. The app calls `serve_reader` for it.
    pub fn reader(model: &Path) -> std::io::Result<Self> {
        Self::with_flag(READER_FLAG, model)
    }

    fn with_flag(flag: &'static str, model: &Path) -> std::io::Result<Self> {
        let app = std::env::current_exe()?;
        let model = model.to_path_buf();
        let command = move || {
            let mut command = Command::new(&app);
            command.arg(flag).arg(&model);
            command
        };
        Ok(Self::with(command, Timing::default()))
    }

    pub fn with(command: impl Fn() -> Command + Send + 'static, timing: Timing) -> Self {
        let desk = Arc::new(Desk::default());
        let mut minder = Minder {
            desk: desk.clone(),
            command: Box::new(command),
            timing,
            running: None,
            crashes: 0,
            rests_until: None,
            id: 0,
        };
        thread::Builder::new().name("voice".into()).spawn(move || minder.mind()).expect("a thread can start");
        Self { desk }
    }

    pub fn line(&self, rank: Rank) -> Line {
        Line { desk: self.desk.clone(), rank }
    }

    /// There will be something to say soon, such as when someone comes to visit.
    pub fn warm_up(&self) {
        self.desk.waiting.lock().unwrap().warms_up = true;
        self.desk.wakes.notify_all();
    }

    /// How many are in the line before one that asks now, without the one that it is at.
    pub fn waiting(&self) -> usize {
        self.desk.waiting.lock().unwrap().jobs.len()
    }

    /// It would answer right away. Otherwise it takes a moment longer.
    pub fn is_ready(&self) -> bool {
        self.desk.is_ready.load(Ordering::Relaxed)
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let mut waiting = self.desk.waiting.lock().unwrap();
        waiting.is_closed = true;
        waiting.jobs.clear();
        self.desk.wakes.notify_all();
    }
}

impl Model for Line {
    fn complete(&mut self, prompt: &Prompt, limits: &Limits, stop: &Stop) -> Result<String, ModelError> {
        let ask = Ask {
            id: 0,
            prompt: prompt.text().into(),
            tokens: limits.tokens,
            within_ms: 0,
            grammar: limits.grammar.clone(),
            seed: limits.seed,
            temperature: limits.temperature,
            weighs: vec![],
        };
        self.ask(ask, limits.within, stop)
    }

    fn weigh(
        &mut self,
        prompt: &Prompt,
        texts: &[&str],
        within: Duration,
        stop: &Stop,
    ) -> Result<Vec<f32>, ModelError> {
        if texts.is_empty() {
            return Ok(vec![]);
        }
        let ask = Ask {
            id: 0,
            prompt: prompt.text().into(),
            tokens: 0,
            within_ms: 0,
            grammar: None,
            seed: 0,
            temperature: 0.0,
            weighs: texts.iter().map(|text| (*text).into()).collect(),
        };
        let said = self.ask(ask, within, stop)?;
        let weights: Vec<f32> = serde_json::from_str(&said).map_err(|_| ModelError::Failed)?;
        if weights.len() == texts.len() { Ok(weights) } else { Err(ModelError::Failed) }
    }
}

impl Line {
    fn ask(&self, ask: Ask, within: Duration, stop: &Stop) -> Result<String, ModelError> {
        let until = Instant::now() + within;
        let (answer, answered) = mpsc::sync_channel(1);
        self.desk.put(Job { rank: self.rank, ask, until, stop: stop.clone(), answer })?;
        loop {
            match answered.recv_timeout(LOOK) {
                Ok(answer) => return answer,
                Err(RecvTimeoutError::Disconnected) => return Err(ModelError::Missing),
                Err(RecvTimeoutError::Timeout) if stop.is_stopped() => return Err(ModelError::Stopped),
                Err(RecvTimeoutError::Timeout) if Instant::now() >= until => return Err(ModelError::Late),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

impl Desk {
    fn put(&self, job: Job) -> Result<(), ModelError> {
        let mut waiting = self.waiting.lock().unwrap();
        if waiting.is_closed {
            return Err(ModelError::Missing);
        }
        waiting.jobs.retain(Job::is_wanted);
        if waiting.jobs.len() >= MOST_WAITING {
            // The latest of the least important ones has to go, and that can be this one.
            let least = waiting.jobs.iter().map(|job| job.rank).min().expect("there are some");
            if job.rank <= least {
                return Err(ModelError::Late);
            }
            let at = waiting.jobs.iter().rposition(|job| job.rank == least).expect("it is one of them");
            let _ = waiting.jobs.remove(at).answer.send(Err(ModelError::Late));
        }
        waiting.jobs.push(job);
        self.wakes.notify_all();
        Ok(())
    }
}

impl Job {
    fn is_wanted(&self) -> bool {
        !self.stop.is_stopped() && Instant::now() < self.until
    }
}

enum Next {
    Job(Job),
    WarmUp,
    /// Without anyone asking it for anything.
    Crashed,
    Nothing,
    Closed,
}

struct Running {
    child: Child,
    to: Option<ChildStdin>,
    from: Receiver<FromModel>,
    started: Instant,
    is_ready: bool,
    /// It was told to stop this one, and has not said yet that it did.
    owes: Option<Instant>,
}

/// The process is of no use any more.
struct Broken;

struct Minder {
    desk: Arc<Desk>,
    command: Box<dyn Fn() -> Command + Send>,
    timing: Timing,
    running: Option<Running>,
    crashes: u32,
    rests_until: Option<Instant>,
    id: u64,
}

impl Minder {
    fn mind(&mut self) {
        loop {
            match self.next() {
                Next::Closed => return self.end(),
                Next::Nothing => self.end(),
                Next::Crashed => self.crashed(),
                Next::WarmUp => {
                    self.start();
                }
                Next::Job(job) => {
                    let answer = self.ask(&job);
                    let _ = job.answer.send(answer);
                }
            }
        }
    }

    fn next(&mut self) -> Next {
        let since = Instant::now();
        let mut waiting = self.desk.waiting.lock().unwrap();
        loop {
            if waiting.is_closed {
                return Next::Closed;
            }
            waiting.jobs.retain(Job::is_wanted);
            if let Some(first) = waiting.jobs.iter().map(|job| job.rank).max() {
                let at = waiting.jobs.iter().position(|job| job.rank == first).expect("it is one of them");
                return Next::Job(waiting.jobs.remove(at));
            }
            if std::mem::take(&mut waiting.warms_up) {
                return Next::WarmUp;
            }
            waiting = match &mut self.running {
                None => self.desk.wakes.wait(waiting).unwrap(),
                Some(running) => {
                    if since.elapsed() >= self.timing.idle {
                        return Next::Nothing;
                    }
                    loop {
                        match running.from.try_recv() {
                            Ok(said) => running.hear(&said, &self.desk.is_ready),
                            Err(TryRecvError::Empty) => break,
                            Err(TryRecvError::Disconnected) => return Next::Crashed,
                        }
                    }
                    let rest = self.timing.idle.saturating_sub(since.elapsed());
                    // Until it is ready there is something to wait for.
                    let rest = if running.is_ready { rest } else { rest.min(LOOK) };
                    self.desk.wakes.wait_timeout(waiting, rest).unwrap().0
                }
            };
        }
    }

    /// Whether there is a process now, which may still have to read its file.
    fn start(&mut self) -> bool {
        if self.running.is_some() {
            return true;
        }
        if self.rests_until.is_some_and(|until| Instant::now() < until) {
            return false;
        }
        match run((self.command)()) {
            Ok(running) => self.running = Some(running),
            Err(_) => self.crashed(),
        }
        self.running.is_some()
    }

    fn ask(&mut self, job: &Job) -> Result<String, ModelError> {
        if !self.start() {
            return Err(ModelError::Failed);
        }
        self.id += 1;
        let running = self.running.as_mut().expect("it has just begun");
        let answer = running.ask(job, self.id, &self.timing, &self.desk.is_ready);
        match answer {
            Ok(answer) => {
                if answer.is_ok() {
                    self.crashes = 0;
                }
                answer
            }
            Err(Broken) => {
                self.crashed();
                Err(ModelError::Failed)
            }
        }
    }

    fn crashed(&mut self) {
        self.end();
        let rest = self.timing.rest.saturating_mul(1 << self.crashes.min(10)).min(LONGEST_REST);
        self.rests_until = Some(Instant::now() + rest);
        self.crashes += 1;
    }

    fn end(&mut self) {
        self.desk.is_ready.store(false, Ordering::Relaxed);
        let Some(mut running) = self.running.take() else { return };
        // That is how it learns that it is not needed any more.
        running.to.take();
        for _ in 0..50 {
            if matches!(running.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(LOOK);
        }
        let _ = running.child.kill();
        let _ = running.child.wait();
    }
}

fn run(mut command: Command) -> std::io::Result<Running> {
    // What llama.cpp complains about can have the words in it.
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn()?;
    let out = child.stdout.take().expect("it has one");
    let to = child.stdin.take();
    let (send, from) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(out).lines() {
            let Ok(line) = line else { return };
            // Anything else is not from us.
            let Ok(said) = serde_json::from_str(&line) else { continue };
            if send.send(said).is_err() {
                return;
            }
        }
    });
    Ok(Running { child, to, from, started: Instant::now(), is_ready: false, owes: None })
}

impl Running {
    fn tell(&mut self, what: &ToModel) -> Result<(), Broken> {
        let mut line = serde_json::to_string(what).map_err(|_| Broken)?;
        line.push('\n');
        let to = self.to.as_mut().ok_or(Broken)?;
        to.write_all(line.as_bytes()).and_then(|()| to.flush()).map_err(|_| Broken)
    }

    fn hear(&mut self, said: &FromModel, is_ready: &AtomicBool) {
        if let FromModel::Ready = said {
            self.is_ready = true;
            is_ready.store(true, Ordering::Relaxed);
        } else {
            self.owes = None;
        }
    }

    fn ask(
        &mut self,
        job: &Job,
        id: u64,
        timing: &Timing,
        is_ready: &AtomicBool,
    ) -> Result<Result<String, ModelError>, Broken> {
        let within = job.until.saturating_duration_since(Instant::now());
        self.tell(&ToModel::Ask(Ask { id, within_ms: within.as_millis() as u64, ..job.ask.clone() }))?;
        loop {
            match self.from.recv_timeout(LOOK) {
                Ok(said) => {
                    self.hear(&said, is_ready);
                    match said {
                        FromModel::Done { id: of, text } if of == id => return Ok(Ok(text)),
                        FromModel::Not { id: of, why } if of == id => return Ok(Err(why.into())),
                        // That one nobody waits for any more.
                        _ => {}
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return Err(Broken),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if !self.is_ready && self.started.elapsed() > timing.start {
                return Err(Broken);
            }
            if self.is_ready && self.owes.is_some_and(|since| since.elapsed() > timing.stuck) {
                return Err(Broken);
            }
            if !job.is_wanted() {
                self.tell(&ToModel::Stop(id))?;
                self.owes.get_or_insert_with(Instant::now);
                return Ok(Err(if job.stop.is_stopped() { ModelError::Stopped } else { ModelError::Late }));
            }
        }
    }
}
