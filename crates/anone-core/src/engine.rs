use crate::{
    api::{Api, Error},
    clock,
    core::{Answer, Core, Job, View},
    notifier::{self, Notice},
    scene::{Scene, Stage},
    types::*,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::{
    sync::{mpsc, oneshot, watch},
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
    Stop(oneshot::Sender<()>),
}

/// The running app of one person. Dropping it hides everything.
pub struct Engine {
    api: Api,
    input: mpsc::Sender<Input>,
    view: watch::Receiver<View>,
}

impl Engine {
    /// Must be called within a Tokio runtime.
    pub fn start(api: Api, stage: impl Stage) -> Self {
        // reqwest and tungstenite would otherwise each expect the other to choose.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let (input, inputs) = mpsc::channel(64);
        let (views, view) = watch::channel(View::default());
        tokio::spawn(run(api.clone(), stage, input.downgrade(), inputs, views));
        Self { api, input, view }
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

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64)
}

async fn run(
    api: Api,
    mut stage: impl Stage,
    // Weak, so that the loop ends when the engine is dropped.
    input: mpsc::WeakSender<Input>,
    mut inputs: mpsc::Receiver<Input>,
    views: watch::Sender<View>,
) {
    let mut core = Core::default();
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
                Some(Input::Stop(done)) => {
                    stage.show(&Scene::default());
                    let _ = timeout(GOODBYE, say_goodbye(&api, &core)).await;
                    let _ = done.send(());
                    return;
                }
            },
            Some(notice) = notices.recv() => match notice {
                Notice::Online => core.set_online(true),
                Notice::Offline => core.set_online(false),
                Notice::Event(Event::Changed { revision }) => core.saw_revision(revision),
                Notice::Event(Event::Turn { turn }) => core.turn_changed(turn),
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
    tokio::join!(lived, guest, own);
}
