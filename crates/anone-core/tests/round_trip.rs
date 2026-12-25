//! Two PCs and a real server. `pnpm test:e2e` starts the server and runs this.

use anone_core::{Actor, Api, Engine, Entrance, Error, Place, Scene, Stage, View, types::*};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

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
        if timeout(Duration::from_secs(10), wait).await.is_err() {
            panic!("{} never saw {what}: {:?} {:?}", self.name, self.scene(), *view.borrow());
        }
    }

    fn visit(&self) -> Visit {
        let view = self.engine.view();
        let state = view.borrow().state.clone().unwrap();
        state.visits.into_iter().rfind(|v| v.state != VisitState::Closed).expect("a visit")
    }

    async fn asks(&self, host: &Pc, note: Option<&str>) {
        let request = RequestVisit { id: Uuid::new_v4(), host_id: host.user, minutes: 15, note: note.map(Into::into) };
        self.engine.api().request_visit(self.mascot, &request).await.unwrap();
        self.engine.refresh().await;
    }

    async fn acts(&self, action: VisitAction) {
        let visit = self.visit();
        self.engine.api().act(visit.mascot_id, visit.id, action).await.unwrap();
    }
}

#[tokio::test]
#[ignore = "needs a server, see scripts/e2e.mjs"]
async fn a_visit_a_pin_and_home_again() {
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
            code: code.into(),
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

    // Aki asks, Ren agrees, and Mimo moves.
    aki.asks(&ren, Some("紙飛行機の続き、気になってるんだって")).await;
    ren.sees("the question", |pc, _| pc.scene().notice.is_some()).await;
    assert!(aki.actor(Place::Own).is_some(), "Mimo waits at home");
    ren.acts(VisitAction::Accept).await;
    ren.sees("Mimo", |pc, _| pc.actor(Place::Guest).is_some()).await;
    let guest = ren.actor(Place::Guest).unwrap();
    assert_eq!((guest.name.as_str(), guest.pin, guest.cue.unwrap().entrance), ("ミモ", None, Entrance::FirstVisit));
    aki.sees("the cushion", |pc, _| pc.scene().cushion.is_some_and(|c| c.until.is_some())).await;
    assert_eq!(aki.actor(Place::Own), None);

    // Ren talks to Mimo and picks a pin. Aki hears nothing of it.
    ren.engine.say(aki.mascot, "この前の飛行機どうなった？".into()).await.unwrap();
    ren.sees("an answer", |_, view| view.turns[&aki.mascot].iter().any(|t| t.status == TurnStatus::Done)).await;
    let visit = ren.visit();
    ren.engine.api().give_pin(aki.mascot, visit.id, Pin::PaperPlane).await.unwrap();
    ren.sees("the pin", |pc, _| pc.actor(Place::Guest).unwrap().pin == Some(Pin::PaperPlane)).await;
    let heard = format!("{:?}", *aki.engine.view().borrow());
    assert!(!heard.contains("飛行機どうなった") && !heard.contains("PaperPlane"), "{heard}");

    // What Ren does with Mimo is kept, also when Mimo has just left.
    ren.engine.lived(aki.mascot, Deed::Stroke).await;

    // Home again, with the pin.
    aki.acts(VisitAction::Recall).await;
    aki.sees("Mimo with the pin", |pc, _| pc.actor(Place::Own).is_some_and(|a| a.pin == Some(Pin::PaperPlane))).await;
    assert_eq!(aki.actor(Place::Own).unwrap().cue.unwrap().entrance, Entrance::CameHome);
    assert_eq!((aki.scene().cushion, ren.actor(Place::Guest)), (None, None));

    // Ren's app is closed: Mimo waits. Then it opens, and Mimo comes without another word from Aki.
    ren.engine.api().set_receive(aki.user, Receive::Auto).await.unwrap();
    ren.engine.stop().await;
    drop(ren);
    sleep(Duration::from_millis(500)).await;
    let ren = Pc::start("ren", "http://127.0.0.1:1", &ren_account, &screens);
    aki.asks(&ren, None).await;
    aki.sees("its question", |_, view| {
        view.state.as_ref().unwrap().visits.iter().any(|v| v.state == VisitState::Requested)
    })
    .await;
    sleep(Duration::from_millis(500)).await;
    assert!(aki.actor(Place::Own).is_some());
    let ren = Pc::start("ren", &server, &ren_account, &screens);
    ren.sees("Mimo with Ren's pin", |pc, _| pc.actor(Place::Guest).is_some_and(|a| a.pin == Some(Pin::PaperPlane)))
        .await;

    // Ren closes the app, and Mimo goes home at once.
    ren.engine.stop().await;
    aki.sees("Mimo", |pc, _| pc.actor(Place::Own).is_some()).await;
}
