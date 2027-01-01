//! Two mascots with heads of their own, a real server and a real connection. Nobody tells them what to do. `pnpm test:e2e` runs this.

#[path = "../../anone-peer/tests/relay/mod.rs"]
mod relay;

use anone_core::{Api, Engine, Place, Says, Scene, Stage, types::*};
use anone_head::{Head, Home, Looked, Pace};
use anone_mind::{Error, Event, Feeling, GoalKind, HOLD_MS, Kind, Source, Store, Who, model::NoModel};
use anone_peer::Key;
use anone_voice::Manner;
use std::{
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

/// `scripts/e2e.mjs` looks for this in everything that the server has written down.
const PAINTED: &str = "アキが青い絵を描いていた";
const SECRET: &str = "アキが緑の手紙を書いていた";

/// The server has been told where it is.
static RELAY: LazyLock<relay::Relay> =
    LazyLock::new(|| relay::Relay::stays(std::env::var("ANONE_E2E_RELAY").expect("ANONE_E2E_RELAY").parse().unwrap()));

#[derive(Clone)]
struct Pc {
    store: Arc<Mutex<Store>>,
    scene: Arc<Mutex<Scene>>,
    /// All that could be read there, and who said it.
    lines: Arc<Mutex<Vec<(Uuid, String)>>>,
    /// How many windows there are to look at, and how often it has set out to one.
    windows: Arc<Mutex<(u32, u32)>>,
    /// It only goes where its person sends it.
    waits: bool,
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

    fn can_observe(&self) -> bool {
        self.windows.lock().unwrap().0 > 0
    }

    fn observe(&self) -> bool {
        let mut windows = self.windows.lock().unwrap();
        *windows = (windows.0 - 1, windows.1 + 1);
        true
    }

    fn goes_by_itself(&self) -> bool {
        !self.waits
    }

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
        let store = Store::in_memory().unwrap();
        Self {
            store: Arc::new(Mutex::new(store)),
            scene: Arc::default(),
            lines: Arc::default(),
            windows: Arc::default(),
            waits: false,
        }
    }

    fn start(&self, me: &Account, thinks: Duration) -> (Arc<Engine>, Head) {
        let server = std::env::var("ANONE_E2E_SERVER").expect("ANONE_E2E_SERVER");
        let api = Api::new(&server, &me.token).with_own_head();
        api.use_relay_only(false);
        api.use_key(Key::from_bytes(&std::array::from_fn(|i| me.mascot_id.as_bytes()[i % 16])));
        let engine = Arc::new(Engine::start(api, self.clone()));
        let pace = Pace {
            thinks,
            haste: 1,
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
    LazyLock::force(&RELAY);
    let server = std::env::var("ANONE_E2E_SERVER").expect("ANONE_E2E_SERVER");
    let code = std::env::var("ANONE_E2E_CODE").expect("ANONE_E2E_CODE");
    let join = async |name: &str, mascot_name: &str, code: String| {
        let Account { token, mascot_id, .. } = Account::new(Uuid::new_v4());
        let (name, mascot_name) = (name.into(), mascot_name.into());
        Api::join(&server, &NewAccount { token, mascot_id, name, mascot_name, look: None, code: Some(code) })
            .await
            .unwrap()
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
    {
        // It has met someone, and has bought something for the next one who comes.
        let mut store = there.store.lock().unwrap();
        let met = event(3 * day, Kind::Talked, Source::Did, Who::Mascot(Uuid::from_u128(8)), "ルルと話した", &["ルル"]);
        store.remember(&met, &met.fact, None).unwrap();
        store.earns(20, met.at).unwrap();
        assert!(store.browses(met.at).unwrap());
        store.unpacks(met.at + day.as_millis() as i64).unwrap();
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
    assert!(here.facts().iter().any(|fact| fact == "ポポにマフラーをもらった"));
    assert!(there.facts().iter().any(|fact| fact == "ミモにマフラーをあげた"));
    assert!(here.store.lock().unwrap().things().unwrap().contains_key("scarf"));
    assert_eq!(here.store.lock().unwrap().thing_to_tell().unwrap().unwrap().0.id, "scarf");
    assert!(there.facts().iter().any(|fact| fact.starts_with("ミモと") && fact.contains("の話をした")));
    let store = there.store.lock().unwrap();
    for entry in store.entries().unwrap().iter().filter(|entry| entry.event.source == Source::Heard) {
        let others = store.atoms(anone_mind::Listener::Friend(Uuid::from_u128(9)), &[entry.id]).unwrap();
        assert!(others.is_empty(), "it passes on what it has heard");
    }
}

/// It has the same reason to go, and waits until it is sent.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server, see scripts/e2e.mjs"]
async fn it_stays_until_its_person_sends_it() {
    let (aki, ren) = friends().await;
    let (here, there) = (Pc { waits: true, ..Pc::new() }, Pc::new());
    let painted = event(Duration::from_secs(3600), Kind::Seen, Source::Seen, Who::Owner, "海の絵を見た", &["絵", "海"]);
    {
        let mut store = here.store.lock().unwrap();
        store.remember(&painted, &painted.fact, None).unwrap();
        store.pass(HOLD_MS).unwrap();
    }
    let (_ren_engine, _ren_head) = there.start(&ren, Duration::from_secs(24 * 3600));
    there.until("at home", Pc::is_home).await;
    let (_aki_engine, head) = here.start(&aki, Duration::from_millis(500));
    here.until("at home", Pc::is_home).await;
    sleep(Duration::from_secs(5)).await;
    assert!(here.is_home(), "nobody has sent it");
    assert!(head.go(Uuid::new_v4()).await.unwrap().is_err(), "that is nobody it knows");

    assert!(head.go(ren.user_id).await.unwrap().is_ok());
    here.until("out", |pc| pc.facts().iter().any(|fact| fact == "ポポの家に遊びに行った")).await;
    here.until("home again", Pc::is_home).await;
}

/// It looks at one window at a time. What a guest or so has interrupted is the same goal when it gets to it again.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server, see scripts/e2e.mjs"]
async fn it_takes_up_a_look_that_was_interrupted() {
    let (aki, _) = friends().await;
    let here = Pc::new();
    here.windows.lock().unwrap().0 = 2;
    let (_engine, head) = here.start(&aki, Duration::from_millis(100));
    let goals = || here.store.lock().unwrap().goals(0).unwrap();
    here.until("curious", |pc| pc.windows.lock().unwrap().1 == 1).await;
    sleep(Duration::from_secs(1)).await;
    assert_eq!(here.windows.lock().unwrap().1, 1, "it is still at the first one");
    let first = goals();
    assert_eq!((first.len(), first[0].1.kind), (1, GoalKind::Observe));
    head.observed(Looked::Interrupted);
    here.until("curious again", |pc| pc.windows.lock().unwrap().1 == 2).await;
    assert_eq!(goals(), first);
    head.observed(Looked::Done);
    here.until("done", |pc| pc.store.lock().unwrap().goals(0).unwrap().iter().all(|goal| goal.0 != first[0].0)).await;
}
