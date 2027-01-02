//! Two PCs and a real server. `pnpm test:e2e` starts the server and runs this.

use anone_core::{Actor, Api, Engine, Entrance, Error, Place, Scene, Stage, View, types::*};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

/// The days go by a hundred times faster on this server, and a mascot still goes out only when it likes.
const PATIENCE: Duration = Duration::from_secs(60);

/// Who is on which screen. Fails the test as soon as one mascot is on two.
#[derive(Clone, Default)]
struct Screens(Arc<Mutex<Vec<(&'static str, Scene)>>>);

struct Screen(&'static str, Screens);

impl Stage for Screen {
    fn show(&mut self, scene: &Scene) {
        let mut screens = self.1.0.lock().unwrap();
        screens.retain(|(name, _)| *name != self.0);
        screens.push((self.0, scene.clone()));
        let mut shown: Vec<Uuid> = screens.iter().flat_map(|(_, s)| s.actors.iter().map(|a| a.mascot_id)).collect();
        shown.sort();
        let all = shown.len();
        shown.dedup();
        assert_eq!(all, shown.len(), "a mascot is in two places: {screens:?}");
    }
}

struct Pc {
    name: &'static str,
    engine: Engine,
    screens: Screens,
    mascot: Uuid,
    user: Uuid,
}

impl Pc {
    fn start(name: &'static str, server: &str, account: &Account, screens: &Screens) -> Self {
        let engine = Engine::start(Api::new(server, &account.token), Screen(name, screens.clone()));
        Self { name, engine, screens: screens.clone(), mascot: account.mascot_id, user: account.user_id }
    }

    fn scene(&self) -> Scene {
        let screens = self.screens.0.lock().unwrap();
        screens.iter().find(|(name, _)| *name == self.name).map(|(_, s)| s.clone()).unwrap_or_default()
    }

    fn actor(&self, place: Place) -> Option<Actor> {
        self.scene().actors.into_iter().find(|a| a.place == place)
    }

    async fn sees(&self, what: &str, test: impl Fn(&Self, &View) -> bool) {
        let view = self.engine.view();
        let wait = async {
            while !test(self, &view.borrow()) {
                sleep(Duration::from_millis(20)).await;
            }
        };
        if timeout(PATIENCE, wait).await.is_err() {
            panic!("{} never saw {what}: {:?} {:?}", self.name, self.scene(), *view.borrow());
        }
    }

    fn visit(&self) -> Visit {
        let view = self.engine.view();
        let state = view.borrow().state.clone().unwrap();
        state.visits.into_iter().rfind(|v| v.state != VisitState::Closed).expect("a visit")
    }

    async fn acts(&self, action: VisitAction) {
        let visit = self.visit();
        self.engine.api().act(visit.mascot_id, visit.id, action).await.unwrap();
    }
}

#[tokio::test]
#[ignore = "needs a server, see scripts/e2e.mjs"]
async fn a_visit_and_home_again() {
    let server = std::env::var("ANONE_E2E_SERVER").expect("ANONE_E2E_SERVER");
    let code = std::env::var("ANONE_E2E_CODE").expect("ANONE_E2E_CODE");
    let screens = Screens::default();

    let new = |name: &str, mascot_name: &str, code: &str| {
        let Account { token, mascot_id, .. } = Account::new(Uuid::new_v4());
        NewAccount {
            token,
            mascot_id,
            name: name.into(),
            mascot_name: mascot_name.into(),
            look: None,
            code: Some(code.into()),
        }
    };
    let aki = new("アキ", "ミモ", &code);
    assert!(matches!(Api::check_code(&server, "wrong").await, Err(Error::Refused(ErrorCode::BadCode))));
    Api::check_code(&server, &code).await.unwrap();
    let account = Api::join(&server, &aki).await.unwrap();
    assert_eq!((&account.token, account.mascot_id), (&aki.token, aki.mascot_id));
    let aki = Pc::start("aki", &server, &account, &screens);
    aki.sees("Mimo", |pc, view| view.online && pc.actor(Place::Own).is_some()).await;
    let invite = aki.engine.api().create_invite().await.unwrap();
    let ren_account = new("レン", "ポポ", &invite.code);
    let first = Api::join(&server, &ren_account).await.unwrap();
    // As if the answer had been lost.
    let ren_account = Api::join(&server, &ren_account).await.unwrap();
    assert!(first == ren_account);
    let ren = Pc::start("ren", &server, &ren_account, &screens);
    ren.sees("Popo", |pc, view| view.online && pc.actor(Place::Own).is_some()).await;
    aki.sees("Ren", |_, view| view.state.as_ref().unwrap().friends.len() == 1).await;
    assert_eq!(aki.engine.api().friends_online().await.unwrap(), [ren.user]);

    aki.engine.feels(aki.mascot, Mood { energy: 5, curiosity: 50, company: 40, space: 0 }).await;

    // Mimo has a new friend and goes to see her, without asking anyone. Popo would like to come too, but Aki rests today.
    aki.engine.api().rest(true).await.unwrap();
    aki.engine.api().set_note(ren.user, Some("紙飛行機の続き、気になってるんだって")).await.unwrap();
    ren.sees("Mimo", |pc, _| pc.actor(Place::Guest).is_some()).await;
    let guest = ren.actor(Place::Guest).unwrap();
    assert_eq!((guest.name.as_str(), guest.cue.unwrap().entrance), ("ミモ", Entrance::FirstVisit));
    let mood = guest.mood.unwrap();
    assert!((5..50).contains(&mood.energy), "it is as tired as it was, or a bit less: {mood:?}");
    aki.sees("the cushion", |pc, _| pc.scene().cushion.is_some()).await;
    assert_eq!(aki.actor(Place::Own), None);
    assert_eq!(aki.visit().deadline, None);

    // Ren talks to Mimo. Aki hears nothing of it.
    ren.engine.say(aki.mascot, "この前の飛行機どうなった？".into(), None).await.unwrap();
    ren.sees("an answer", |_, view| {
        view.turns.get(&aki.mascot).is_some_and(|all| all.iter().any(|t| t.status == TurnStatus::Done))
    })
    .await;
    let visit = ren.visit();
    let heard = format!("{:?}", *aki.engine.view().borrow());
    assert!(!heard.contains("飛行機どうなった"), "{heard}");

    // What Ren does with Mimo is kept, also when Mimo has just left.
    ren.engine.lived(aki.mascot, Deed::Stroke).await;

    // Ren gives Mimo something to say at home, and Aki does not hear it before that.
    ren.engine.api().set_reply(aki.mascot, visit.id, "また来てね").await.unwrap();

    // Aki calls. Now or a little later Mimo is home again.
    aki.acts(VisitAction::Call).await;
    aki.sees("an answer", |_, view| view.state.as_ref().unwrap().visits.iter().any(|v| v.called.is_some())).await;
    aki.sees("Mimo", |pc, _| pc.actor(Place::Own).is_some()).await;
    assert_eq!(aki.actor(Place::Own).unwrap().cue.unwrap().entrance, Entrance::CameHome);
    aki.sees("a message", |pc, _| pc.scene().tales.iter().any(|tale| tale.kind == TaleKind::Message)).await;
    aki.engine.attend(aki.mascot).await;
    aki.sees("the words", |pc, _| {
        pc.actor(Place::Own).and_then(|a| a.says).is_some_and(|says| says.text == "レンから「また来てね」")
    })
    .await;
    // What it has told is gone, also for the server.
    aki.sees("no message", |_, view| {
        view.state.as_ref().unwrap().tales.iter().all(|tale| tale.kind != TaleKind::Message)
    })
    .await;
    assert_eq!((aki.scene().cushion, ren.actor(Place::Guest)), (None, None));

    // Ren closes the app. Popo can go out all the same, now that Aki does not rest any more.
    ren.engine.api().rest(true).await.unwrap();
    ren.engine.stop().await;
    drop(ren);
    let is_gone = async {
        while !aki.engine.api().friends_online().await.unwrap().is_empty() {
            sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(Duration::from_secs(5), is_gone).await.expect("Ren is offline as soon as her app is closed");
    aki.engine.api().rest(false).await.unwrap();
    aki.sees("Popo", |pc, _| pc.actor(Place::Guest).is_some_and(|a| a.name == "ポポ")).await;
    let ren = Pc::start("ren", &server, &ren_account, &screens);
    ren.sees("the cushion", |pc, _| pc.scene().cushion.is_some()).await;

    // Aki closes the app, and Popo goes home at once.
    aki.engine.stop().await;
    ren.sees("Popo", |pc, _| pc.actor(Place::Own).is_some()).await;

    // Ren wants the server to forget her. Asked again, it does not know her, and Aki has no friend any more.
    ren.engine.api().leave().await.unwrap();
    assert!(matches!(ren.engine.api().leave().await, Err(Error::Refused(ErrorCode::Unauthorized))));
    let aki = Pc::start("aki", &server, &account, &screens);
    aki.sees("nobody", |_, view| view.state.as_ref().is_some_and(|state| state.friends.is_empty())).await;
    aki.engine.stop().await;
}
