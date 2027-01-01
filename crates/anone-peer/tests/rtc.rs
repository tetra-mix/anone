//! Real connections, between two ends in one process.

mod relay;

use anone_peer::{Dial, Ice, Link, Ways, answer, offer};
use relay::{Relay, WORD, own_address};
use std::time::Duration;
use tokio::time::{Instant, timeout};

async fn dial(change: impl Fn(String) -> String) -> (Dial, Dial) {
    dial_by([Ways::default(), Ways::default()], change).await
}

async fn dial_by([ours, theirs]: [Ways; 2], change: impl Fn(String) -> String) -> (Dial, Dial) {
    let (call, here) = offer(&ours).await.unwrap();
    let (reply, there) = answer(&theirs, &change(call)).await.unwrap();
    here.accept(&change(reply)).await.unwrap();
    (here, there)
}

async fn open(dials: (Dial, Dial)) -> (Link, Link) {
    let both = async { tokio::join!(dials.0.open(), dials.1.open()) };
    let (here, there) = timeout(Duration::from_secs(10), both).await.expect("they find each other in time");
    (here.unwrap(), there.unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn texts_arrive_in_order_and_both_notice_when_one_hangs_up() {
    let (here, mut there) = open(dial(|sdp| sdp).await).await;
    for n in 0..100 {
        here.said.send(format!("{n}番目")).await.unwrap();
    }
    for n in 0..100 {
        assert_eq!(there.heard.recv().await.unwrap(), format!("{n}番目"));
    }
    here.said.send("またね".into()).await.unwrap();
    drop(here);
    assert_eq!(there.heard.recv().await.unwrap(), "またね", "the last words still get there");
    let hung_up = Instant::now();
    assert_eq!(timeout(Duration::from_secs(8), there.heard.recv()).await.unwrap(), None);
    println!("noticed after {:?}", hung_up.elapsed());
}

/// Someone between the two has put in the fingerprint of another key.
#[tokio::test(flavor = "multi_thread")]
async fn nobody_else_can_take_the_call() {
    let forged = |sdp: String| {
        let lines = sdp.lines().map(|line| match line.strip_prefix("a=fingerprint:sha-256 ") {
            Some(_) => format!("a=fingerprint:sha-256 {}", ["AB"; 32].join(":")),
            None => line.to_owned(),
        });
        lines.collect::<Vec<_>>().join("\r\n") + "\r\n"
    };
    let (_here, there) = dial(forged).await;
    let opened = timeout(Duration::from_secs(8), there.open()).await.ok().flatten();
    assert!(opened.is_none(), "it talks to someone whose key it does not know");
}

async fn talk((here, mut there): (Link, Link)) {
    here.said.send("やあ".into()).await.unwrap();
    assert_eq!(there.heard.recv().await.unwrap(), "やあ");
}

fn candidates(sdp: &str) -> Vec<&str> {
    sdp.lines().filter(|line| line.starts_with("a=candidate:")).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_relay_helps_when_there_is_no_direct_way() {
    let relay = Relay::open(0).await;
    let ways = || Ways { ice: vec![relay.ice(WORD)], relay_only: false };
    // All addresses but those at the relay lead nowhere.
    let cut = |sdp: String| {
        assert!(candidates(&sdp).iter().any(|line| line.contains(" typ host")), "{sdp}");
        sdp.lines().filter(|line| !line.contains(" typ host")).map(|line| format!("{line}\r\n")).collect()
    };
    talk(open(dial_by([ways(), ways()], cut).await).await).await;
    assert!(relay.asked() > 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn with_only_the_relay_the_own_address_does_not_get_out() {
    let relay = Relay::open(0).await;
    let (own, at) = (own_address().to_string(), relay.at.port().to_string());
    let hidden = Ways { ice: vec![relay.ice(WORD)], relay_only: true };
    let only_relays = |sdp: String| {
        let candidates = candidates(&sdp);
        assert!(!candidates.is_empty());
        for line in candidates {
            assert!(line.ends_with(" typ relay raddr 0.0.0.0 rport 0"), "{line}");
        }
        // The relay of this test has the same address, and is in the candidates. Nothing else may be.
        let rest = sdp.lines().filter(|line| !line.starts_with("a=candidate:"));
        assert!(!rest.clone().any(|line| line.contains(&own) || line.contains(&at)), "{sdp}");
        sdp
    };
    talk(open(dial_by([hidden.clone(), hidden.clone()], only_relays).await).await).await;

    // It is enough that one of the two wants it.
    let (call, here) = offer(&hidden).await.unwrap();
    let (reply, there) = answer(&Ways::default(), &only_relays(call)).await.unwrap();
    here.accept(&reply).await.unwrap();
    talk(open((here, there)).await).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn with_only_the_relay_there_is_no_other_way() {
    assert!(offer(&Ways { ice: vec![], relay_only: true }).await.is_err());
    // It does not let this PC in.
    let relay = Relay::open(0).await;
    let (call, _here) = offer(&Ways { ice: vec![relay.ice("wrong")], relay_only: true }).await.unwrap();
    assert_eq!(candidates(&call), [""; 0]);
}

/// Whoever gets the call listens for anything that does not come from the relay.
#[tokio::test(flavor = "multi_thread")]
async fn with_only_the_relay_nothing_is_sent_from_here() {
    let relay = Relay::open(0).await;
    let (call, here) = offer(&Ways { ice: vec![relay.ice(WORD)], relay_only: true }).await.unwrap();
    let port = |line: &str| line.split(' ').nth(5).unwrap().parse::<u16>().unwrap();
    let relays: Vec<u16> = candidates(&call).into_iter().map(port).collect();
    let ear = tokio::net::UdpSocket::bind((own_address(), 0)).await.unwrap();
    let (reply, _there) = answer(&Ways::default(), &call).await.unwrap();
    let to_the_ear = |line: &str| match line.starts_with("a=candidate:") {
        true => {
            let mut parts: Vec<String> = line.split(' ').map(Into::into).collect();
            (parts[4], parts[5]) = (own_address().to_string(), ear.local_addr().unwrap().port().to_string());
            parts.join(" ") + "\r\n"
        }
        false => format!("{line}\r\n"),
    };
    here.accept(&reply.lines().map(to_the_ear).collect::<String>()).await.unwrap();
    let mut heard = 0;
    let _ = timeout(Duration::from_secs(3), async {
        loop {
            let (_, from) = ear.recv_from(&mut [0; 2_000]).await.unwrap();
            assert!(relays.contains(&from.port()), "{from} is not the relay");
            heard += 1;
        }
    })
    .await;
    assert!(heard > 0);
}

/// With credentials as `generate-ice-servers` of Cloudflare hands them out, in `ANONE_TURN`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the network and a relay of Cloudflare"]
async fn the_relay_of_cloudflare_works() {
    let all: serde_json::Value = serde_json::from_str(&std::env::var("ANONE_TURN").unwrap()).unwrap();
    let text = |value: &serde_json::Value| value.as_str().map(Into::into);
    let ice = |one: &serde_json::Value| Ice {
        urls: one["urls"].as_array().unwrap().iter().filter_map(text).collect(),
        username: text(&one["username"]),
        credential: text(&one["credential"]),
    };
    let ways = |relay_only| Ways { ice: all["iceServers"].as_array().unwrap().iter().map(ice).collect(), relay_only };
    for (ours, theirs) in [(true, true), (true, false), (false, true), (false, false)] {
        let began = Instant::now();
        talk(open(dial_by([ways(ours), ways(theirs)], |sdp| sdp).await).await).await;
        println!("relay only {ours} {theirs}: {:?}", began.elapsed());
    }
}
