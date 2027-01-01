//! Real connections with iroh, between two PCs in one process, and a relay in the same.

mod iroh_relay;

use anone_peer::{Key, Link, Net, Peer, Station};
use iroh::{
    Endpoint, EndpointAddr, RelayMap, RelayMode, SecretKey, TransportAddr,
    endpoint::{Connection, presets},
};
use iroh_relay::{IrohRelay, WORD};
use std::time::Duration;
use tokio::time::{Instant, sleep, timeout};
use uuid::Uuid;

const PATIENCE: Duration = Duration::from_secs(10);

fn net(relay: &IrohRelay, relay_only: bool) -> Net {
    Net { relays: vec![relay.url.clone()], token: Some(WORD.into()), relay_only }
}

fn station() -> Station {
    Station::new(Key::generate())
}

fn peer(station: &Station, nonce: Uuid) -> Peer {
    Peer { id: station.id(), nonce }
}

/// `aki` calls `ren`.
async fn meet(aki: (&Station, &Net), ren: (&Station, &Net)) -> (Link, Link) {
    let nonce = Uuid::new_v4();
    let (to, from) = (peer(ren.0, nonce), peer(aki.0, nonce));
    let both = async { tokio::join!(aki.0.call(aki.1, &to), ren.0.wait(ren.1, &from)) };
    let (here, there) = timeout(PATIENCE, both).await.expect("they find each other in time");
    (here.unwrap(), there.unwrap())
}

async fn talk((here, there): &mut (Link, Link)) {
    here.said.send("やあ".into()).await.unwrap();
    assert_eq!(there.heard.recv().await.unwrap(), "やあ");
    there.said.send("いらっしゃい".into()).await.unwrap();
    assert_eq!(here.heard.recv().await.unwrap(), "いらっしゃい");
}

async fn ends(link: &mut Link) {
    let end = timeout(PATIENCE, async { while link.heard.recv().await.is_some() {} }).await;
    end.expect("it notices");
}

#[tokio::test(flavor = "multi_thread")]
async fn texts_arrive_in_order_and_both_notice_when_one_hangs_up() {
    let relay = IrohRelay::open(0).await;
    for relay_only in [false, true] {
        let net = net(&relay, relay_only);
        let (here, mut there) = meet((&station(), &net), (&station(), &net)).await;
        let Link { said, heard: mut left } = here;
        let many = async {
            for n in 0..100 {
                said.send(format!("{n}番目")).await.unwrap();
            }
            said.send("またね".into()).await.unwrap();
            drop(said);
            left.recv().await
        };
        let all = async {
            for n in 0..100 {
                assert_eq!(there.heard.recv().await.unwrap(), format!("{n}番目"));
            }
            assert_eq!(there.heard.recv().await.unwrap(), "またね", "the last words still get there");
            let hung_up = Instant::now();
            assert_eq!(there.heard.recv().await, None);
            hung_up.elapsed()
        };
        let (left, noticed) = timeout(PATIENCE, async { tokio::join!(many, all) }).await.unwrap();
        assert_eq!(left, None);
        println!("relay only {relay_only}: noticed after {noticed:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn it_can_call_before_the_other_one_waits() {
    let relay = IrohRelay::open(0).await;
    let (net, aki, ren) = (net(&relay, false), station(), station());
    let nonce = Uuid::new_v4();
    let (to, from) = (peer(&ren, nonce), peer(&aki, nonce));
    let late = async {
        sleep(Duration::from_secs(2)).await;
        ren.wait(&net, &from).await.unwrap()
    };
    let (here, there) = timeout(PATIENCE, async { tokio::join!(aki.call(&net, &to), late) }).await.unwrap();
    talk(&mut (here.unwrap(), there)).await;
}

/// Each of them gets nowhere, and the right one still gets through after that.
#[tokio::test(flavor = "multi_thread")]
async fn only_the_right_one_gets_in_and_only_once() {
    let relay = IrohRelay::open(0).await;
    let (net, aki, ren, mio) = (net(&relay, false), station(), station(), station());
    let nonce = Uuid::new_v4();
    let (to, from) = (peer(&ren, nonce), peer(&aki, nonce));
    let waits = tokio::spawn({
        let (ren, net) = (ren.clone(), net.clone());
        async move { ren.wait(&net, &from).await.unwrap() }
    });
    let gets_nowhere = async |who: &Station, to: &Peer| {
        assert!(timeout(Duration::from_secs(3), who.call(&net, to)).await.is_err());
    };
    gets_nowhere(&mio, &to).await;
    gets_nowhere(&aki, &peer(&ren, Uuid::new_v4())).await;
    assert!(!waits.is_finished());

    let here = timeout(PATIENCE, aki.call(&net, &to)).await.unwrap().unwrap();
    let mut both = (here, waits.await.unwrap());
    gets_nowhere(&aki, &to).await;
    talk(&mut both).await;
}

/// The server has named another key than the one that the other PC has.
#[tokio::test(flavor = "multi_thread")]
async fn a_call_for_another_key_does_not_arrive() {
    let relay = IrohRelay::open(0).await;
    let (net, aki, ren) = (net(&relay, false), station(), station());
    let nonce = Uuid::new_v4();
    let (to, from) = (peer(&station(), nonce), peer(&aki, nonce));
    let both = async {
        tokio::select! { _ = aki.call(&net, &to) => {}, _ = ren.wait(&net, &from) => {} }
    };
    assert!(timeout(Duration::from_secs(4), both).await.is_err());
    assert!(aki.call(&net, &Peer { id: "nonsense".into(), nonce }).await.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_relay_that_lets_it_in_there_is_no_way() {
    let relay = IrohRelay::open(0).await;
    let (aki, ren) = (station(), station());
    let none = Net { relays: vec![], token: None, relay_only: false };
    assert!(aki.call(&none, &peer(&ren, Uuid::new_v4())).await.is_none());

    let wrong = Net { token: Some("wrong".into()), ..net(&relay, true) };
    let nonce = Uuid::new_v4();
    let (to, from) = (peer(&ren, nonce), peer(&aki, nonce));
    let right = net(&relay, false);
    let both = async {
        tokio::select! { _ = aki.call(&wrong, &to) => {}, _ = ren.wait(&right, &from) => {} }
    };
    assert!(timeout(Duration::from_secs(4), both).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn two_lines_can_share_a_station_and_another_net_ends_them() {
    let relay = IrohRelay::open(0).await;
    let (open, hidden) = (net(&relay, false), net(&relay, true));
    let (aki, ren) = (station(), station());
    let mut out = meet((&aki, &open), (&ren, &open)).await;
    let mut back = meet((&ren, &open), (&aki, &open)).await;
    talk(&mut out).await;
    talk(&mut back).await;
    assert_eq!(relay.came(), 2, "each of them is there once");

    let mut anew = meet((&aki, &hidden), (&ren, &open)).await;
    for link in [&mut out.0, &mut out.1, &mut back.0, &mut back.1] {
        ends(link).await;
    }
    talk(&mut anew).await;

    // Nobody is left, so it goes, and comes back when it is needed again.
    drop((out, back, anew));
    sleep(Duration::from_secs(1)).await;
    talk(&mut meet((&aki, &open), (&ren, &open)).await).await;
}

/// The other PC, with nothing but iroh. It tells by which ways it is connected to `to` within a few seconds.
async fn looks_at(relay: &IrohRelay, aki: SecretKey, to: &Peer) -> (Connection, Vec<TransportAddr>, Endpoint) {
    let url: iroh::RelayUrl = relay.url.parse().unwrap();
    let map = RelayMap::from(url.clone()).with_auth_token(WORD);
    let builder = Endpoint::builder(presets::Minimal).secret_key(aki).relay_mode(RelayMode::Custom(map));
    let endpoint = builder.bind().await.unwrap();
    let address = EndpointAddr::new(to.id.parse().unwrap()).with_relay_url(url);
    let connection = loop {
        if let Ok(connection) = endpoint.connect(address.clone(), b"anone/visit/1").await {
            let (mut send, mut recv) = connection.open_bi().await.unwrap();
            let nonce = to.nonce.to_string();
            send.write_all(&[&(nonce.len() as u32).to_be_bytes(), nonce.as_bytes()].concat()).await.unwrap();
            // It stays open for as long as the connection.
            std::mem::forget(send);
            if recv.read_exact(&mut [0; 4]).await.is_ok() {
                std::mem::forget(recv);
                break connection;
            }
        }
    };
    let mut seen = Vec::new();
    for _ in 0..40 {
        for path in connection.paths().iter() {
            if !seen.contains(path.remote_addr()) {
                seen.push(path.remote_addr().clone());
            }
        }
        sleep(Duration::from_millis(100)).await;
    }
    (connection, seen, endpoint)
}

#[tokio::test(flavor = "multi_thread")]
async fn with_only_the_relay_the_other_one_never_sees_an_address() {
    let relay = IrohRelay::open(0).await;
    for relay_only in [false, true] {
        let (ren, aki, nonce) = (station(), SecretKey::generate(), Uuid::new_v4());
        let (from, to) = (Peer { id: aki.public().to_string(), nonce }, peer(&ren, nonce));
        let net = net(&relay, relay_only);
        let (link, (connection, seen, endpoint)) =
            tokio::join!(ren.wait(&net, &from), looks_at(&relay, aki.clone(), &to));
        assert!(link.is_some() && connection.close_reason().is_none());
        let is_direct = seen.iter().any(|way| !matches!(way, TransportAddr::Relay(_)));
        // The first is to show that it would be seen.
        assert_eq!(is_direct, !relay_only, "{seen:?}");
        endpoint.close().await;
    }
}

/// With nothing but the relay, it has to be noticed when that is gone.
#[tokio::test(flavor = "multi_thread")]
async fn without_the_relay_a_hidden_line_ends() {
    let relay = IrohRelay::open(0).await;
    let net = net(&relay, true);
    let (aki, ren) = (station(), station());
    let mut both = meet((&aki, &net), (&ren, &net)).await;
    talk(&mut both).await;
    relay.close().await;
    let gone = Instant::now();
    tokio::join!(ends(&mut both.0), ends(&mut both.1));
    println!("noticed after {:?}", gone.elapsed());
}

/// With the URLs of relays in `ANONE_RELAYS`, separated by spaces, as in `IROH_RELAYS` of the server.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the network and relays that let everyone in"]
async fn the_public_relays_work() {
    let relays: Vec<String> = std::env::var("ANONE_RELAYS").unwrap().split(' ').map(Into::into).collect();
    for relay_only in [true, false] {
        for _ in 0..5 {
            let net = Net { relays: relays.clone(), token: None, relay_only };
            let began = Instant::now();
            let mut both = meet((&station(), &net), (&station(), &net)).await;
            let open = began.elapsed();
            talk(&mut both).await;
            println!("relay only {relay_only}: {open:?}, and there and back in {:?}", began.elapsed() - open);
        }
    }
}
