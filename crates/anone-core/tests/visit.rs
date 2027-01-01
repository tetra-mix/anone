//! Two PCs whose mascots have their heads at home, a real server and real connections. `pnpm test:e2e` runs this.

#[path = "../../anone-peer/tests/iroh_relay/mod.rs"]
mod iroh_relay;
#[path = "../../anone-peer/tests/relay/mod.rs"]
mod relay;

use anone_core::{Api, Engine, Heard, Meeting, Place, Scene, Stage, View, types::*};
use anone_mind::{
    Draft, Event, Feeling, HOLD_MS, Kind, Listener, Source, Store, Who,
    wire::{BodyDeed, Heard as Words, Message, Why},
};
use anone_peer::{Key, Side, Tell, Untold};
use std::{
    process::Stdio,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader, Lines},
    process::{Child, ChildStdout, Command},
    sync::broadcast,
    time::{sleep, timeout},
};
use uuid::Uuid;

const PATIENCE: Duration = Duration::from_secs(30);
/// `scripts/e2e.mjs` looks for these in everything that the server has written down.
const SAID: &str = "青い紙飛行機を折ってたよ";
const ASKED: &str = "緑の封筒は届いたかな";

fn server() -> String {
    std::env::var("ANONE_E2E_SERVER").expect("ANONE_E2E_SERVER")
}

/// Where the relay of iroh is to be, when the visits are by iroh. The server has been told the same.
fn iroh_port() -> Option<u16> {
    std::env::var("ANONE_E2E_IROH").ok().map(|port| port.parse().unwrap())
}

/// It is there for all tests, and lasts longer than the runtime of any of them.
static IROH_RELAY: LazyLock<Option<iroh_relay::IrohRelay>> = LazyLock::new(|| {
    let port = iroh_port()?;
    let (opened, relay) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            opened.send(iroh_relay::IrohRelay::open(port).await).unwrap();
            std::future::pending::<()>().await;
        });
    });
    Some(relay.recv().unwrap())
});

/// The same each time that this person's PC starts.
fn key(me: &Account) -> Key {
    Key::from_bytes(&std::array::from_fn(|i| me.mascot_id.as_bytes()[i % 16]))
}

#[derive(Clone, Default)]
struct Screen(Arc<Mutex<Scene>>);

impl Stage for Screen {
    fn show(&mut self, scene: &Scene) {
        *self.0.lock().unwrap() = scene.clone();
    }
}

struct Pc {
    engine: Engine,
    heard: broadcast::Receiver<Heard>,
    screen: Screen,
    me: Account,
}

impl Pc {
    fn start(me: &Account) -> Self {
        let screen = Screen::default();
        let api = Api::new(&server(), &me.token).with_own_head();
        api.use_relay_only(false);
        if iroh_port().is_some() {
            api.use_key(key(me));
        }
        let engine = Engine::start(api, screen.clone());
        let heard = engine.hears();
        Self { engine, heard, screen, me: me.clone() }
    }

    fn shows(&self, mascot: Uuid) -> bool {
        self.screen.0.lock().unwrap().actors.iter().any(|actor| actor.mascot_id == mascot)
    }

    fn is_home(&self) -> bool {
        let scene = self.screen.0.lock().unwrap();
        scene.actors.iter().any(|actor| actor.place == Place::Own) && scene.cushion.is_none()
    }

    fn meeting(&self) -> Option<Meeting> {
        self.engine.meetings().borrow().first().copied()
    }

    async fn sees(&self, what: &str, test: impl Fn(&Self, &View) -> bool) {
        let view = self.engine.view();
        let wait = async {
            while !test(self, &view.borrow()) {
                sleep(Duration::from_millis(20)).await;
            }
        };
        if timeout(PATIENCE, wait).await.is_err() {
            panic!("never saw {what}: {:?} {:?}", self.screen.0.lock().unwrap(), *view.borrow());
        }
    }

    async fn meets(&self, what: &str) -> Meeting {
        self.sees(what, |pc, _| pc.meeting().is_some()).await;
        self.meeting().unwrap()
    }

    async fn hears(&mut self) -> Heard {
        timeout(PATIENCE, self.heard.recv()).await.expect("nothing was said").unwrap()
    }
}

async fn friends() -> (Account, Account) {
    LazyLock::force(&IROH_RELAY);
    let code = std::env::var("ANONE_E2E_CODE").expect("ANONE_E2E_CODE");
    let join = async |name: &str, mascot_name: &str, code: String| {
        let Account { token, mascot_id, .. } = Account::new(Uuid::new_v4());
        let (name, mascot_name) = (name.into(), mascot_name.into());
        Api::join(&server(), &NewAccount { token, mascot_id, name, mascot_name, look: None, code: Some(code) })
            .await
            .unwrap()
    };
    let aki = join("アキ", "ミモ", code).await;
    let invite = Api::new(&server(), &aki.token).create_invite().await.unwrap();
    (aki, join("レン", "ポポ", invite.code).await)
}

/// Both are at home and know each other.
async fn two() -> (Pc, Pc) {
    let (aki, ren) = friends().await;
    let (aki, ren) = (Pc::start(&aki), Pc::start(&ren));
    for pc in [&aki, &ren] {
        let knows = |view: &View| view.online && view.state.as_ref().is_some_and(|state| state.friends.len() == 1);
        pc.sees("its own mascot", |pc, view| pc.is_home() && knows(view)).await;
    }
    (aki, ren)
}

/// What `text` has to go through before it may be told to the friend.
async fn say(pc: &Pc, text: &str, reply_to: Uuid) -> Result<Uuid, Untold> {
    // Asked once. If the visit ends after this, it is up to the engine to keep the words back.
    let Meeting { together, .. } = pc.meeting().ok_or(Untold::NoLine)?;
    let mut store = Store::in_memory().unwrap();
    let event = Event {
        at: 0,
        kind: Kind::Seen,
        source: Source::Seen,
        who: Who::Owner,
        fact: text.into(),
        topics: vec![],
        feeling: Feeling::Curious,
        peer: None,
        visit: None,
        from: vec![],
    };
    let event = store.remember(&event, text, None).unwrap();
    store.pass(HOLD_MS).unwrap();
    let atoms = store.atoms(Listener::Friend(together.friend), &[event]).unwrap();
    let draft = Draft { text: text.into(), atoms, known: vec![], epoch: store.epoch().unwrap() };
    let words = store.release(draft, Some(together), true).unwrap();
    pc.engine.tell_words(words, Some(reply_to)).await
}

/// The mascot of `from` goes to see the one of `to`, they talk, and it comes home.
async fn visit(from: &mut Pc, to: &mut Pc) {
    let (mascot, visit) = (from.me.mascot_id, from.engine.set_out(to.me.user_id).await.unwrap().id);
    let wait = async {
        while !to.shows(mascot) {
            assert!(
                !from.screen.0.lock().unwrap().actors.is_empty() || from.screen.0.lock().unwrap().cushion.is_some()
            );
            sleep(Duration::from_millis(5)).await;
        }
        assert!(!from.shows(mascot), "it is in two places");
    };
    timeout(PATIENCE, wait).await.expect("it gets there");
    let (head, body) = (from.meets("the other PC").await, to.meets("the other PC").await);
    assert_eq!((head.side, head.together.visit, head.together.friend), (Side::Head, visit, to.me.user_id));
    assert_eq!((body.side, body.together.visit, body.together.friend), (Side::Body, visit, from.me.user_id));

    let turn = to.engine.tell(visit, Tell::Turn { reply_to: None }).await.unwrap();
    let got = from.hears().await.got;
    assert_eq!((got.id, &got.message), (turn, &Message::Turn { reply_to: None }));
    let said = say(from, SAID, turn).await.unwrap();
    let got = to.hears().await.got;
    let Message::Say { words, .. } = &got.message else { panic!("{got:?}") };
    assert_eq!((got.id, words.text()), (said, SAID));
    to.engine.tell(visit, Tell::Shown { say: said }).await.unwrap();
    assert_eq!(from.hears().await.got.message, Message::Shown { say: said });
    // The person there says something, and it does not go by the server.
    to.engine.tell(visit, Tell::Person(Words(ASKED.into()))).await.unwrap();
    assert_eq!(from.hears().await.got.message, Message::Person { text: Words(ASKED.into()) });
    to.engine.tell(visit, Tell::Body(BodyDeed::Played)).await.unwrap();
    assert_eq!(from.hears().await.got.message, Message::Body { deed: BodyDeed::Played });

    from.engine.end_visit(visit, Why::HadEnough).await;
    assert_eq!(to.hears().await.got.message, Message::Leave { why: Why::HadEnough });
    from.sees("its mascot back", |pc, _| pc.is_home()).await;
    assert!(!to.shows(mascot), "it is in two places");
    assert_eq!((from.meeting(), to.meeting()), (None, None));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server, see scripts/e2e.mjs"]
async fn there_and_back_again_both_ways() {
    let (mut aki, mut ren) = two().await;
    visit(&mut aki, &mut ren).await;
    visit(&mut ren, &mut aki).await;
}

/// The server of this test hands out the way to a relay, and the PCs do not tell each other any other one.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server with a relay, see scripts/e2e.mjs"]
async fn there_and_back_again_by_way_of_a_relay() {
    let relay = relay::Relay::open(std::env::var("ANONE_E2E_RELAY").unwrap().parse().unwrap()).await;
    let (mut aki, mut ren) = two().await;
    for pc in [&aki, &ren] {
        pc.engine.api().use_relay_only(true);
    }
    visit(&mut aki, &mut ren).await;
    let asked = relay.asked();
    assert!(asked > 0);
    visit(&mut ren, &mut aki).await;
    assert!(relay.asked() > asked);
}

/// The server of this test names a relay of iroh.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server with a relay of iroh, see scripts/e2e.mjs"]
async fn by_iroh_the_address_can_be_hidden_during_a_visit() {
    let (mut aki, mut ren) = two().await;
    let way = |pc: &Pc| pc.engine.view().borrow().state.as_ref()?.visits.first()?.link.as_ref().map(|link| link.nonce);
    let visit = aki.engine.set_out(ren.me.user_id).await.unwrap().id;
    let there = aki.meets("Ren").await;
    ren.meets("Aki").await;
    let (relay, old) = (IROH_RELAY.as_ref().unwrap(), way(&aki).unwrap());
    let came = relay.came();
    aki.engine.api().use_relay_only(true);
    for pc in [&aki, &ren] {
        let is_anew = |pc: &Pc, _: &View| pc.meeting().is_some() && way(pc).is_some_and(|nonce| nonce != old);
        pc.sees("the same visit by another connection", is_anew).await;
    }
    assert!(relay.came() > came, "it has started anew");
    assert_eq!(aki.meeting(), Some(there));
    assert!(ren.shows(aki.me.mascot_id) && !aki.shows(aki.me.mascot_id));
    let turn = ren.engine.tell(visit, Tell::Turn { reply_to: None }).await.unwrap();
    assert_eq!(aki.hears().await.got.id, turn);
    say(&aki, SAID, turn).await.unwrap();
    assert!(matches!(ren.hears().await.got.message, Message::Say { .. }));
}

/// Someone with an app from before, or whose PC cannot keep a key.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server with a relay of iroh, see scripts/e2e.mjs"]
async fn by_iroh_only_when_both_can() {
    let (aki, ren) = friends().await;
    let start = |me: &Account| {
        let screen = Screen::default();
        let api = Api::new(&server(), &me.token).with_own_head();
        api.use_relay_only(false);
        let engine = Engine::start(api, screen.clone());
        Pc { heard: engine.hears(), engine, screen, me: me.clone() }
    };
    let (mut aki, mut ren) = (Pc::start(&aki), start(&ren));
    for pc in [&aki, &ren] {
        pc.sees("its own mascot", |pc, view| pc.is_home() && view.online).await;
    }
    visit(&mut aki, &mut ren).await;
    visit(&mut ren, &mut aki).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server, see scripts/e2e.mjs"]
async fn not_a_word_after_the_friendship_is_over() {
    let (mut aki, mut ren) = two().await;
    let visit = aki.engine.set_out(ren.me.user_id).await.unwrap().id;
    aki.meets("Ren").await;
    ren.meets("Aki").await;
    let turn = ren.engine.tell(visit, Tell::Turn { reply_to: None }).await.unwrap();
    aki.hears().await;
    // Aki's PC goes on talking for as long as it does not know.
    let (ended, _) = tokio::join!(ren.engine.unfriend(aki.me.user_id), async {
        for _ in 0..5 {
            let _ = say(&aki, SAID, turn).await;
        }
    });
    ended.unwrap();
    while ren.heard.try_recv().is_ok() {}
    for _ in 0..20 {
        let _ = say(&aki, SAID, turn).await;
        sleep(Duration::from_millis(50)).await;
    }
    assert!(ren.heard.try_recv().is_err());
    assert_eq!(ren.engine.tell(visit, Tell::Turn { reply_to: None }).await, Err(Untold::NoLine));
    aki.sees("its mascot back", |pc, _| pc.is_home()).await;
    assert!(!ren.shows(aki.me.mascot_id));
}

// ---- A PC that goes off in the middle of it ----

/// Aki's PC, in a process of its own. It says when its mascot comes and goes, and sets out when it is told to.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "another test starts it"]
async fn a_pc_of_its_own() {
    let Ok(account) = std::env::var("ANONE_E2E_ACCOUNT") else { return };
    let pc = Pc::start(&serde_json::from_str(&account).unwrap());
    if let Ok(friend) = std::env::var("ANONE_E2E_GOES_TO") {
        pc.sees("its mascot", |pc, _| pc.is_home()).await;
        pc.engine.set_out(friend.parse().unwrap()).await.unwrap();
    }
    let mut known = (false, false);
    loop {
        let now = (pc.is_home(), pc.meeting().is_some());
        if now != known {
            println!("\nhome {} meets {}", now.0, now.1);
            known = now;
        }
        sleep(Duration::from_millis(10)).await;
    }
}

struct Other(Child, Lines<BufReader<ChildStdout>>);

impl Other {
    fn start(account: &Account, goes_to: Option<Uuid>) -> Self {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["a_pc_of_its_own", "--exact", "--ignored", "--nocapture"]);
        command.env("ANONE_E2E_ACCOUNT", serde_json::to_string(account).unwrap());
        if let Some(friend) = goes_to {
            command.env("ANONE_E2E_GOES_TO", friend.to_string());
        }
        let mut child = command.stdout(Stdio::piped()).kill_on_drop(true).spawn().unwrap();
        let out = BufReader::new(child.stdout.take().unwrap()).lines();
        Self(child, out)
    }

    async fn says(&mut self, what: &str) {
        let wait = async { while self.1.next_line().await.unwrap().expect("it goes on") != what {} };
        timeout(Duration::from_secs(80), wait).await.unwrap_or_else(|_| panic!("it never said {what}"));
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server, see scripts/e2e.mjs"]
async fn a_guest_without_its_head_goes_home() {
    let (aki, ren) = friends().await;
    let ren = Pc::start(&ren);
    ren.sees("its own mascot", |pc, _| pc.is_home()).await;
    let mut other = Other::start(&aki, Some(ren.me.user_id));
    let there = ren.meets("Aki").await;
    other.says("home false meets true").await;

    // It is back soon enough, and the visit goes on.
    other.0.kill().await.unwrap();
    let mut other = Other::start(&aki, None);
    other.says("home false meets true").await;
    ren.sees("the same visit", |pc, _| pc.meeting() == Some(there)).await;
    assert!(ren.shows(aki.mascot_id));

    // This time it is not.
    other.0.kill().await.unwrap();
    let off = Instant::now();
    ren.sees("that nobody is there", |pc, _| pc.meeting().is_none()).await;
    println!("noticed after {:?}", off.elapsed());
    assert!(ren.shows(aki.mascot_id), "it waits for a moment");
    ren.sees("that the guest is gone", |pc, _| !pc.shows(aki.mascot_id)).await;
    println!("gone after {:?}", off.elapsed());
    assert!(off.elapsed() < Duration::from_secs(20), "{:?}", off.elapsed());
    Other::start(&aki, None).says("home true meets false").await;
    assert!(!ren.shows(aki.mascot_id));
}
