//! Finds the other PC of a visit by way of the server, and then talks to it directly.

use crate::{api::Api, core::Line, types::Ways};
use anone_peer::{Ask, Got, Link, Net, Peer, Side, Tell, Untold, keep};
use std::{collections::HashMap, time::Duration};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
    time::{sleep, timeout},
};
use uuid::Uuid;

/// To find each other. After that the server begins anew, or gives up.
const DIAL: Duration = Duration::from_secs(15);
const RETRY: Duration = Duration::from_secs(1);

pub enum News {
    Up,
    Got(Got),
    Over,
}

/// Dropping it hangs up.
pub struct Running {
    visit: Uuid,
    asks: mpsc::Sender<Ask>,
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
            }
        }
    }

    pub fn visit(&self, nonce: Uuid) -> Option<Uuid> {
        self.running.get(&nonce).map(|line| line.visit)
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
    let task = tokio::spawn(async move {
        let nonce = line.call.nonce;
        let mut relay_only = api.relay_only();
        let hides = *relay_only.borrow_and_update();
        let find = find(&api, &line, hides);
        let talk = async {
            let Ok(Some(link)) = timeout(DIAL, find).await else { return };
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
        };
        tokio::select! {
            () = talk => {}
            // The way that there is now may show what is not to be seen any more. The two then find each other anew.
            Ok(()) = relay_only.changed() => {}
        }
        let _ = out.send((nonce, News::Over)).await;
    });
    Running { visit, asks, task }
}

/// The key of the other PC comes from the server, which knows who has signed in there. So it is as sure as that.
async fn find(api: &Api, line: &Line, relay_only: bool) -> Option<Link> {
    let station = api.station().borrow().clone()?;
    let Ways { peer, relays, token } = ways(api, line).await;
    let net = Net { relays, token, relay_only };
    let peer = Peer { id: peer, nonce: line.call.nonce };
    match line.call.side {
        Side::Head => station.call(&net, &peer).await,
        Side::Body => station.wait(&net, &peer).await,
    }
}

/// The other app may not be back yet, and then the server does not know how to reach it.
async fn ways(api: &Api, line: &Line) -> Ways {
    loop {
        match api.ways(line.mascot, line.call.visit, line.call.nonce).await {
            Ok(known) => return known,
            Err(_) => sleep(RETRY).await,
        }
    }
}
