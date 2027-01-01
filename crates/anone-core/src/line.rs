//! Finds the other PC of a visit by way of the server, and then talks to it directly.

use crate::{
    api::Api,
    core::Line,
    types::{IceServer, Signal, SignalKind},
};
use anone_peer::{Ask, Dial, Got, Ice, Link, Side, Tell, Untold, Ways, answer, keep, offer};
use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
    time::{sleep, timeout},
};
use uuid::Uuid;

/// To find each other. After that the server begins anew, or gives up.
const DIAL: Duration = Duration::from_secs(15);
/// What the server hands on may get lost, because it keeps nothing.
const SAY_AGAIN: Duration = Duration::from_secs(3);
const RETRY: Duration = Duration::from_secs(1);
/// Calls that came before this app knew what they are for.
const MOST_EARLY: usize = 4;

pub enum News {
    Up,
    Got(Got),
    Over,
}

/// Dropping it hangs up.
pub struct Running {
    visit: Uuid,
    asks: mpsc::Sender<Ask>,
    signals: mpsc::Sender<Signal>,
    task: JoinHandle<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// All lines of this PC, by nonce.
#[derive(Default)]
pub struct Lines {
    running: HashMap<Uuid, Running>,
    early: VecDeque<Signal>,
}

impl Lines {
    /// Ends all others, and starts those that are new.
    pub fn keep_only(&mut self, wanted: Vec<Line>, start: impl Fn(Line) -> Option<Running>) {
        self.running.retain(|nonce, _| wanted.iter().any(|line| line.call.nonce == *nonce));
        for line in wanted {
            let nonce = line.call.nonce;
            if self.running.contains_key(&nonce) {
                continue;
            }
            if let Some(running) = start(line) {
                self.running.insert(nonce, running);
                for signal in std::mem::take(&mut self.early) {
                    self.signal(signal);
                }
            }
        }
    }

    pub fn visit(&self, nonce: Uuid) -> Option<Uuid> {
        self.running.get(&nonce).map(|line| line.visit)
    }

    pub fn signal(&mut self, signal: Signal) {
        if let Some(line) = self.running.get(&signal.nonce) {
            let _ = line.signals.try_send(signal);
            return;
        }
        self.early.push_back(signal);
        if self.early.len() > MOST_EARLY {
            self.early.pop_front();
        }
    }

    pub fn tell(&self, visit: Uuid, tell: Tell, reply: oneshot::Sender<Result<Uuid, Untold>>) {
        let line = self.running.values().find(|line| line.visit == visit);
        let ask = (tell, reply);
        let untold = match line {
            Some(line) => line.asks.try_send(ask).err().map(|error| (error.into_inner(), Untold::TooFast)),
            None => Some((ask, Untold::NoLine)),
        };
        if let Some(((_, reply), why)) = untold {
            let _ = reply.send(Err(why));
        }
    }
}

pub fn start(api: Api, line: Line, out: mpsc::Sender<(Uuid, News)>) -> Running {
    let visit = line.call.visit;
    let (asks, all_asks) = mpsc::channel(16);
    let (signals, all_signals) = mpsc::channel(8);
    let task = tokio::spawn(async move {
        let nonce = line.call.nonce;
        if let Ok(Some(link)) = timeout(DIAL, find(&api, &line, all_signals)).await {
            let (news, mut all_news) = mpsc::channel(16);
            let hand_on = async {
                while let Some(news) = all_news.recv().await {
                    let news = match news {
                        anone_peer::News::Up => News::Up,
                        anone_peer::News::Got(got) => News::Got(got),
                    };
                    if out.send((nonce, news)).await.is_err() {
                        return;
                    }
                }
            };
            tokio::join!(keep(link, line.call, all_asks, news), hand_on);
        }
        let _ = out.send((nonce, News::Over)).await;
    });
    Running { visit, asks, signals, task }
}

async fn find(api: &Api, line: &Line, mut signals: mpsc::Receiver<Signal>) -> Option<Link> {
    let ways = ways(api, line).await;
    match line.call.side {
        Side::Head => {
            let (sdp, dial) = offer(&ways).await.ok()?;
            let answer = loop {
                send(api, line, SignalKind::Offer, &sdp).await;
                if let Ok(answer) = timeout(SAY_AGAIN, signals.recv()).await {
                    break answer?;
                }
            };
            dial.accept(&answer.sdp).await.ok()?;
            dial.open().await
        }
        Side::Body => {
            let call = signals.recv().await?;
            let (sdp, dial) = answer(&ways, &call.sdp).await.ok()?;
            reply(api, line, &sdp, dial, signals).await
        }
    }
}

async fn ways(api: &Api, line: &Line) -> Ways {
    let known = loop {
        match api.ways(line.mascot, line.call.visit, line.call.nonce).await {
            Ok(known) => break known,
            Err(_) => sleep(RETRY).await,
        }
    };
    let ice = known.ice.into_iter().map(|IceServer { urls, username, credential }| Ice { urls, username, credential });
    Ways { ice: ice.collect(), relay_only: api.uses_relay_only() }
}

/// Whoever calls again has not heard the answer.
async fn reply(api: &Api, line: &Line, sdp: &str, dial: Dial, mut signals: mpsc::Receiver<Signal>) -> Option<Link> {
    let answers = async {
        loop {
            send(api, line, SignalKind::Answer, sdp).await;
            if signals.recv().await.is_none() {
                return;
            }
        }
    };
    tokio::select! {
        link = dial.open() => link,
        () = answers => None,
    }
}

/// The other app may not be back yet.
async fn send(api: &Api, line: &Line, kind: SignalKind, sdp: &str) {
    let signal = Signal { nonce: line.call.nonce, kind, sdp: sdp.to_owned() };
    while api.signal(line.mascot, line.call.visit, &signal).await.is_err() {
        sleep(RETRY).await;
    }
}
