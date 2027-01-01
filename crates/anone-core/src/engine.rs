use crate::{
    api::{Api, Error},
    clock,
    core::{Answer, Core, Job, Meeting, View},
    line::{self, Lines},
    notifier::{self, Notice},
    scene::{Scene, Stage},
    types::*,
};
use anone_mind::{Released, wire::Why};
use anone_peer::{Got, Tell, Untold};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::{
    sync::{broadcast, mpsc, oneshot, watch},
    time::{MissedTickBehavior, interval, timeout},
};
use uuid::Uuid;

/// How late a lease may be noticed to have ended after the PC slept. Timers do not count sleep, so they cannot be set to
/// the end itself.
const LOOK_EVERY: Duration = Duration::from_millis(500);
const GOODBYE: Duration = Duration::from_secs(1);

enum Input {
    Finished { job: Job, answer: Result<Answer, Error>, sent: Duration },
    Refresh,
    Epoch(Uuid, oneshot::Sender<Option<u64>>),
    Turn(Turn),
    ForgetTurns(Uuid),
    Attend(Uuid),
    Lived(Uuid, Deed),
    Feels(Uuid, Mood),
    RanErrand(Uuid, ErrandDone),
    Told(Uuid, TaleKind),
    Tell(Uuid, Tell, oneshot::Sender<Result<Uuid, Untold>>),
    EndVisit(Uuid),
    Part(Uuid, bool, oneshot::Sender<()>),
    Stop(oneshot::Sender<()>),
}

/// What the other PC of a visit has said.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub meeting: Meeting,
    pub got: Got,
}

/// The running app of one person. Dropping it hides everything.
pub struct Engine {
    api: Api,
    input: mpsc::Sender<Input>,
    view: watch::Receiver<View>,
    meetings: watch::Receiver<Vec<Meeting>>,
    heard: broadcast::Sender<Heard>,
}

impl Engine {
    /// Must be called within a Tokio runtime.
    pub fn start(api: Api, stage: impl Stage) -> Self {
        // reqwest and tungstenite would otherwise each expect the other to choose.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let (input, inputs) = mpsc::channel(64);
        let (views, view) = watch::channel(View::default());
        let (meets, meetings) = watch::channel(Vec::new());
        let (heard, _) = broadcast::channel(64);
        let out = Out { views, meets, heard: heard.clone() };
        tokio::spawn(run(api.clone(), stage, input.downgrade(), inputs, out));
        Self { api, input, view, meetings, heard }
    }

    /// With whom this PC can talk right now. Look here right before the policy has its last look at something that goes out.
    pub fn meetings(&self) -> watch::Receiver<Vec<Meeting>> {
        self.meetings.clone()
    }

    /// What the other PCs say from now on.
    pub fn hears(&self) -> broadcast::Receiver<Heard> {
        self.heard.subscribe()
    }

    /// The own mascot wants to go and see a friend. Only for an [`Api`] with its own head. Where it is then is in the meetings.
    pub async fn set_out(&self, friend: Uuid) -> Result<Visit, Error> {
        let visit = self.api.set_out(friend).await;
        self.refresh().await;
        visit
    }

    /// Says something to the other PC of a visit, and returns the ID with which that refers to it. It is never said twice, so
    /// whatever is not [shown](Tell::Shown) there may or may not have been heard.
    pub async fn tell(&self, visit: Uuid, tell: Tell) -> Result<Uuid, Untold> {
        let (reply, answer) = oneshot::channel();
        let _ = self.input.send(Input::Tell(visit, tell, reply)).await;
        answer.await.unwrap_or(Err(Untold::NoLine))
    }

    /// The same, for words of a mascot.
    pub async fn tell_words(&self, words: Released, reply_to: Option<Uuid>) -> Result<Uuid, Untold> {
        self.tell(words.to().visit, Tell::Say { words, reply_to }).await
    }

    /// The own mascot comes home, or the guest has to go. It goes on until the server knows, even when nobody waits for this
    /// any more: the line is gone before that, and with it goes whoever was talking.
    pub async fn end_visit(&self, visit: Uuid, why: Why) {
        let input = self.input.clone();
        let end = tokio::spawn(async move {
            let (reply, answer) = oneshot::channel();
            let _ = input.send(Input::Tell(visit, Tell::Leave(why), reply)).await;
            let _ = answer.await;
            let _ = input.send(Input::EndVisit(visit)).await;
        });
        let _ = end.await;
    }

    /// Ends a friendship. The line to that person is cut first, whether the server answers or not.
    pub async fn unfriend(&self, friend: Uuid) -> Result<(), Error> {
        self.part(friend, true).await;
        let ended = self.api.unfriend(friend).await;
        if ended.is_err() {
            self.part(friend, false).await;
        }
        self.refresh().await;
        ended
    }

    async fn part(&self, friend: Uuid, is_so: bool) {
        let (done, wait) = oneshot::channel();
        let _ = self.input.send(Input::Part(friend, is_so, done)).await;
        let _ = wait.await;
    }

    pub fn view(&self) -> watch::Receiver<View> {
        self.view.clone()
    }

    pub fn api(&self) -> &Api {
        &self.api
    }

    /// Call it after a change through `api`, to see it without waiting for the server to tell.
    pub async fn refresh(&self) {
        let _ = self.input.send(Input::Refresh).await;
    }

    /// `sent_to` is the company that the person has been told it goes to.
    pub async fn say(&self, mascot_id: Uuid, text: String, sent_to: Option<String>) -> Result<Turn, Error> {
        let (reply, epoch) = oneshot::channel();
        let _ = self.input.send(Input::Epoch(mascot_id, reply)).await;
        let epoch = epoch.await.ok().flatten().ok_or(Error::Refused(ErrorCode::LeaseLost))?;
        let said = SendTurn { id: Uuid::new_v4(), mascot_id, epoch, text, sent_to };
        let turn = match self.api.say(&said).await {
            // It may have arrived all the same. With the same ID it is not said twice.
            Err(Error::Offline) => self.api.say(&said).await?,
            answer => answer?,
        };
        let _ = self.input.send(Input::Turn(turn.clone())).await;
        self.lived(mascot_id, Deed::Talk).await;
        Ok(turn)
    }

    /// Something that was said to a mascot that is here, whose head is not on the server. It is only kept while it is here.
    pub async fn show_turn(&self, turn: Turn) {
        let _ = self.input.send(Input::Turn(turn)).await;
    }

    pub async fn clear_turns(&self, mascot: Uuid) -> Result<(), Error> {
        self.api.clear_turns(mascot).await?;
        let _ = self.input.send(Input::ForgetTurns(mascot)).await;
        Ok(())
    }

    /// The person turns to a mascot.
    pub async fn attend(&self, mascot: Uuid) {
        let _ = self.input.send(Input::Attend(mascot)).await;
    }

    /// The own mascot has told what it had to tell.
    pub async fn told(&self, visit: Uuid, kind: TaleKind) {
        let _ = self.input.send(Input::Told(visit, kind)).await;
    }

    /// Something has happened to a mascot that is here.
    pub async fn lived(&self, mascot: Uuid, deed: Deed) {
        let _ = self.input.send(Input::Lived(mascot, deed)).await;
    }

    /// How a mascot that is here feels by now.
    pub async fn feels(&self, mascot: Uuid, mood: Mood) {
        let _ = self.input.send(Input::Feels(mascot, mood)).await;
    }

    /// A mascot has done what it had in mind, or the other one did not want to.
    pub async fn ran_errand(&self, mascot: Uuid, errand: ErrandDone) {
        let _ = self.input.send(Input::RanErrand(mascot, errand)).await;
    }

    /// Hides everything and sends the guest home. Takes a second at most: what the server does not hear now, it finds out
    /// when the leases end.
    pub async fn stop(&self) {
        let (done, wait) = oneshot::channel();
        if self.input.send(Input::Stop(done)).await.is_ok() {
            let _ = wait.await;
        }
    }
}

/// Where what comes of it goes.
struct Out {
    views: watch::Sender<View>,
    meets: watch::Sender<Vec<Meeting>>,
    heard: broadcast::Sender<Heard>,
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64)
}

async fn run(
    api: Api,
    mut stage: impl Stage,
    // Weak, so that the loop ends when the engine is dropped.
    input: mpsc::WeakSender<Input>,
    mut inputs: mpsc::Receiver<Input>,
    Out { views, meets, heard }: Out,
) {
    let mut core = Core::default();
    let mut lines = Lines::default();
    let (line_news, mut from_lines) = mpsc::channel(64);
    let mut shown = Scene::default();
    let (notices_in, mut notices) = mpsc::channel(64);
    tokio::spawn(notifier::listen(api.clone(), notices_in));
    let mut look = interval(LOOK_EVERY);
    look.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        // Requests run next to this loop, so that nothing can hold up the end of a lease.
        let jobs = core.poll(clock::now());
        let scene = core.scene();
        if scene != shown {
            stage.show(&scene);
            shown = scene;
        }
        views.send_if_modified(|view| {
            let next = core.view();
            let changed = *view != next;
            *view = next;
            changed
        });
        lines.keep_only(core.lines(), |line| Some(line::start(api.clone(), line, line_news.clone())));
        meets.send_if_modified(|known| {
            let next = core.meetings();
            let changed = *known != next;
            *known = next;
            changed
        });
        // Only now: a job may tell the server that something is off the screen.
        for job in jobs {
            let Some(input) = input.upgrade() else { break };
            let api = api.clone();
            tokio::spawn(async move {
                let sent = clock::now();
                let answer = ask(&api, job).await;
                let _ = input.send(Input::Finished { job, answer, sent }).await;
            });
        }

        tokio::select! {
            received = inputs.recv() => match received {
                None => break,
                Some(Input::Finished { job, answer, sent }) => core.finished(job, answer, sent, clock::now()),
                Some(Input::Refresh) => core.refresh(),
                Some(Input::Epoch(mascot, reply)) => { let _ = reply.send(core.epoch(mascot)); }
                Some(Input::Turn(turn)) => core.turn_changed(turn),
                Some(Input::ForgetTurns(mascot)) => core.forget_turns(mascot),
                Some(Input::Lived(mascot, deed)) => core.lived(mascot, deed, clock::now()),
                Some(Input::Feels(mascot, mood)) => core.feels(mascot, mood, clock::now()),
                Some(Input::RanErrand(mascot, errand)) => core.ran_errand(mascot, errand, clock::now()),
                Some(Input::Told(visit, kind)) => core.told(visit, kind),
                Some(Input::Attend(mascot)) => core.attend(mascot, unix_now()),
                Some(Input::Tell(visit, tell, reply)) => {
                    let meets = core.meetings().iter().any(|meeting| meeting.together.visit == visit);
                    if meets { lines.tell(visit, tell, reply) } else { let _ = reply.send(Err(Untold::NoLine)); }
                }
                Some(Input::EndVisit(visit)) => core.end_visit(visit),
                Some(Input::Part(friend, is_so, done)) => {
                    core.part(friend, is_so);
                    lines.keep_only(core.lines(), |_| None);
                    meets.send_replace(core.meetings());
                    let _ = done.send(());
                }
                Some(Input::Stop(done)) => {
                    stage.show(&Scene::default());
                    for meeting in core.meetings() {
                        lines.tell(meeting.together.visit, Tell::Leave(Why::Closing), oneshot::channel().0);
                    }
                    let _ = timeout(GOODBYE, say_goodbye(&api, &core)).await;
                    let _ = done.send(());
                    return;
                }
            },
            Some((nonce, news)) = from_lines.recv() => match news {
                line::News::Up => core.link_changed(nonce, true),
                line::News::Over => core.link_changed(nonce, false),
                line::News::Got(got) => {
                    let visit = lines.visit(nonce);
                    let meeting = core.meetings().into_iter().find(|meeting| Some(meeting.together.visit) == visit);
                    if let Some(meeting) = meeting {
                        let _ = heard.send(Heard { meeting, got });
                    }
                }
            },
            Some(notice) = notices.recv() => match notice {
                Notice::Online => core.set_online(true),
                Notice::Offline => core.set_online(false),
                Notice::Event(Event::Changed { revision }) => core.saw_revision(revision),
                Notice::Event(Event::Turn { turn }) => core.turn_changed(turn),
                Notice::Event(Event::Signal { signal, .. }) => lines.signal(signal),
            },
            _ = look.tick() => {}
        }
        core.saw_revision(api.revision());
    }
    stage.show(&Scene::default());
}

async fn ask(api: &Api, job: Job) -> Result<Answer, Error> {
    Ok(match job {
        Job::State => Answer::State(Box::new(api.state().await?)),
        Job::Claim { mascot } => Answer::Lease(api.claim(mascot).await?),
        Job::Renew { mascot, epoch } => Answer::Lease(api.renew(mascot, epoch).await?),
        Job::Report { mascot, visit, action } => {
            api.act(mascot, visit, action).await?;
            Answer::Visit
        }
        Job::Link { mascot, visit, action, nonce } => {
            api.link(mascot, visit, action, nonce).await?;
            Answer::Visit
        }
        Job::Turns { mascot } => Answer::Turns(api.turns(mascot).await?),
        Job::Lived { mascot, epoch, news } => {
            api.lived(mascot, &news.of(epoch)).await?;
            Answer::Lived
        }
        Job::Told { visit, kind } => {
            api.told(visit, kind).await?;
            Answer::Told
        }
    })
}

async fn say_goodbye(api: &Api, core: &Core) {
    let lived = async {
        for (mascot, lived) in core.untold() {
            let _ = api.lived(mascot, &lived).await;
        }
    };
    let guest = async {
        if let Some(visit) = core.guest() {
            let _ = api.act(visit.mascot_id, visit.id, VisitAction::Dismiss).await;
            let _ = api.act(visit.mascot_id, visit.id, VisitAction::Hidden).await;
        }
    };
    let own = async {
        let view = core.view();
        if let Some(mascot) = view.state.map(|s| s.me.mascot_id)
            && let Some(epoch) = core.epoch(mascot)
        {
            let _ = api.release(mascot, epoch).await;
        }
    };
    // Its head goes, so it comes home.
    let away = async {
        if let Some(visit) = core.away() {
            let _ = api.act(visit.mascot_id, visit.id, VisitAction::Leave).await;
        }
    };
    tokio::join!(lived, guest, own, away);
}
