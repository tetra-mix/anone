//! Two mascots with heads of their own, a real server and a real connection. Nobody tells them what to do. `pnpm test:e2e` runs this.

use anone_core::{Api, Engine, Place, Says, Scene, Stage, types::*};
use anone_head::{Head, Home, Pace};
use anone_mind::{Error, Event, Feeling, HOLD_MS, Kind, Source, Store, Who, model::NoModel};
use anone_voice::Manner;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

/// `scripts/e2e.mjs` looks for this in everything that the server has written down.
const PAINTED: &str = "アキが青い絵を描いていた";
const SECRET: &str = "アキが緑の手紙を書いていた";

#[derive(Clone)]
struct Pc {
    store: Arc<Mutex<Store>>,
    scene: Arc<Mutex<Scene>>,
    /// All that could be read there, and who said it.
    lines: Arc<Mutex<Vec<(Uuid, String)>>>,
}

impl Stage for Pc {
    fn show(&mut self, scene: &Scene) {
        *self.scene.lock().unwrap() = scene.clone();
    }
}

impl Home for Pc {
    fn memory<T>(&self, action: impl FnOnce(&mut Store) -> Result<T, Error>) -> Option<T> {
        Some(action(&mut self.store.lock().unwrap()).unwrap())
    }

    fn show(&self, mascot: Uuid, says: Says) {
        assert!(self.scene.lock().unwrap().actors.iter().any(|actor| actor.mascot_id == mascot), "it is not here");
        self.lines.lock().unwrap().push((mascot, says.text));
    }

    fn errand(&self, _: Option<Errand>) {}

    fn hour(&self) -> u8 {
        14
    }

    fn manner(&self) -> Manner {
        Manner::Kansai
    }

    fn changed(&self) {}
}

impl Pc {
    fn new() -> Self {
        let mut store = Store::in_memory().unwrap();
        store.set_shares(true).unwrap();
        Self { store: Arc::new(Mutex::new(store)), scene: Arc::default(), lines: Arc::default() }
    }

    fn start(&self, me: &Account, thinks: Duration) -> (Arc<Engine>, Head) {
        let server = std::env::var("ANONE_E2E_SERVER").expect("ANONE_E2E_SERVER");
        let engine = Arc::new(Engine::start(Api::new(&server, &me.token).with_own_head(), self.clone()));
        let pace = Pace {
            thinks,
            settles: Duration::from_millis(200),
            pauses: Duration::from_millis(1500),
            stays: Duration::from_secs(14),
            // The line takes five messages a second at most.
            reads: |_| Duration::from_millis(700),
        };
        let head = Head::start(engine.clone(), self.clone(), Arc::new(|| Box::new(NoModel)), pace);
        (engine, head)
    }

    fn facts(&self) -> Vec<String> {
        self.store.lock().unwrap().entries().unwrap().into_iter().map(|entry| entry.event.fact).collect()
    }

    fn is_home(&self) -> bool {
        let scene = self.scene.lock().unwrap();
        scene.actors.iter().any(|actor| actor.place == Place::Own) && scene.cushion.is_none()
    }

    async fn until(&self, what: &str, test: impl Fn(&Self) -> bool) {
        let wait = async {
            while !test(self) {
                sleep(Duration::from_millis(20)).await;
            }
        };
        let done = timeout(Duration::from_secs(40), wait).await;
        assert!(done.is_ok(), "never {what}: {:?} {:?}", self.facts(), self.lines.lock().unwrap());
    }
}

fn event(ago: Duration, kind: Kind, source: Source, who: Who, fact: &str, topics: &[&str]) -> Event {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    Event {
        at: (now - ago).as_millis() as i64,
        kind,
        source,
        who,
        fact: fact.into(),
        topics: topics.iter().map(|topic| (*topic).into()).collect(),
        feeling: Feeling::Curious,
        peer: if let Who::Mascot(peer) = who { Some(peer) } else { None },
        visit: None,
        from: vec![],
    }
}

async fn friends() -> (Account, Account) {
    let server = std::env::var("ANONE_E2E_SERVER").expect("ANONE_E2E_SERVER");
    let code = std::env::var("ANONE_E2E_CODE").expect("ANONE_E2E_CODE");
    let join = async |name: &str, mascot_name: &str, code: String| {
        let Account { token, mascot_id, .. } = Account::new(Uuid::new_v4());
        let (name, mascot_name) = (name.into(), mascot_name.into());
        Api::join(&server, &NewAccount { token, mascot_id, name, mascot_name, look: None, code }).await.unwrap()
    };
    let aki = join("アキ", "ミモ", code).await;
    let invite = Api::new(&server, &aki.token).create_invite().await.unwrap();
    (aki, join("レン", "ポポ", invite.code).await)
}

/// The scene that all of this is for: something happens at home, it makes the mascot think of a friend, it goes there and tells
/// that, and both remember it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server, see scripts/e2e.mjs"]
async fn it_goes_to_tell_a_friend_what_it_has_seen() {
    let (aki, ren) = friends().await;
    let (here, there) = (Pc::new(), Pc::new());
    let (day, hour) = (Duration::from_secs(24 * 3600), Duration::from_secs(3600));
    {
        let mut store = here.store.lock().unwrap();
        let popo = Who::Mascot(ren.mascot_id);
        let likes = event(
            3 * day,
            Kind::Talked,
            Source::Heard,
            popo,
            "ポポが、好きな色は青だと言っていた",
            &["好きな色", "青"],
        );
        store.remember(&likes, &likes.fact, None).unwrap();
        let painted = event(hour, Kind::Seen, Source::Seen, Who::Owner, PAINTED, &["絵", "青"]);
        store.remember(&painted, PAINTED, None).unwrap();
        let secret = event(hour / 2, Kind::Seen, Source::Owner, Who::Owner, SECRET, &["手紙", "緑"]);
        store.remember(&secret, SECRET, Some("これはないしょね")).unwrap();
        store.pass(HOLD_MS).unwrap();
    }
    let (_ren_engine, _ren_head) = there.start(&ren, day);
    there.until("at home", Pc::is_home).await;
    // What it likes can be told from now on, too.
    there.until("awake", |pc| pc.facts().iter().any(|fact| fact.contains("友達になった"))).await;
    there.store.lock().unwrap().pass(HOLD_MS).unwrap();

    let (_aki_engine, _aki_head) = here.start(&aki, Duration::from_millis(500));
    here.until("out", |pc| pc.facts().iter().any(|fact| fact == "ポポの家に遊びに行った")).await;
    there
        .until("told", |pc| {
            pc.lines.lock().unwrap().iter().any(|(who, line)| *who == aki.mascot_id && line.contains("青い絵"))
        })
        .await;
    here.until("home again", Pc::is_home).await;

    let lines = there.lines.lock().unwrap().clone();
    for (who, line) in &lines {
        println!("{}「{line}」", if *who == aki.mascot_id { "ミモ" } else { "ポポ" });
    }
    println!("ミモ: {:#?}\nポポ: {:#?}", here.facts(), there.facts());
    assert!(!lines.iter().any(|(_, line)| line.contains("手紙")), "that was a secret");
    assert!(lines.iter().filter(|(_, line)| line.contains("青い絵")).count() == 1, "it says that once");
    {
        let store = here.store.lock().unwrap();
        let painted = store.entries().unwrap().into_iter().find(|entry| entry.event.fact == PAINTED).unwrap();
        assert_eq!(store.told(painted.id).unwrap().iter().map(|(who, _)| *who).collect::<Vec<_>>(), [ren.user_id]);
    }
    assert!(there.facts().iter().any(|fact| fact == "ミモが遊びに来た"));
    assert!(there.facts().iter().any(|fact| fact.starts_with("ミモと") && fact.contains("の話をした")));
    let store = there.store.lock().unwrap();
    for entry in store.entries().unwrap().iter().filter(|entry| entry.event.source == Source::Heard) {
        let others = store.atoms(anone_mind::Listener::Friend(Uuid::from_u128(9)), &[entry.id]).unwrap();
        assert!(others.is_empty(), "it passes on what it has heard");
    }
}
