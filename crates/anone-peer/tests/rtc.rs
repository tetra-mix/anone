//! Real connections, between two ends in one process.

use anone_peer::{Dial, Link, answer, offer};
use std::time::Duration;
use tokio::time::{Instant, timeout};

async fn dial(change: impl Fn(String) -> String) -> (Dial, Dial) {
    let (call, here) = offer(&[]).await.unwrap();
    let (reply, there) = answer(&[], &change(call)).await.unwrap();
    here.accept(&reply).await.unwrap();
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
