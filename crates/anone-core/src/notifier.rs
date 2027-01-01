use crate::{api::Api, types::Event};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::{
    sync::mpsc::Sender,
    time::{Instant, sleep, timeout_at},
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

const PING_EVERY: Duration = Duration::from_secs(30);
const MAX_WAIT: Duration = Duration::from_secs(60);

pub enum Notice {
    Online,
    Offline,
    Event(Event),
}

/// Listens until `out` is closed, and connects again when the line breaks. It only brings hints: whoever listens asks the
/// server for what counts. So another transport can take its place.
pub async fn listen(api: Api, out: Sender<Notice>) {
    if api.is_alone() {
        let _ = out.send(Notice::Online).await;
        return out.closed().await;
    }
    let mut wait = Duration::from_secs(1);
    while !out.is_closed() {
        let started = Instant::now();
        let _ = connection(&api, &out).await;
        if out.send(Notice::Offline).await.is_err() {
            return;
        }
        if started.elapsed() > MAX_WAIT {
            wait = Duration::from_secs(1);
        }
        sleep(wait).await;
        wait = (wait * 2).min(MAX_WAIT);
    }
}

async fn connection(api: &Api, out: &Sender<Notice>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut request = api.events_url().into_client_request()?;
    request.headers_mut().insert("authorization", api.authorization().parse()?);
    if let Some((name, value)) = api.brain() {
        request.headers_mut().insert(name, value.parse()?);
    }
    let (mut socket, _) = tokio::time::timeout(Duration::from_secs(10), connect_async(request)).await??;
    out.send(Notice::Online).await?;

    let mut waits_for_pong = false;
    loop {
        // The server answers "ping" without waking up. Silence after it means that the line is dead.
        let next = timeout_at(Instant::now() + PING_EVERY, socket.next());
        let message = tokio::select! {
            next = next => next,
            () = out.closed() => return Ok(()),
        };
        match message {
            Err(_) if waits_for_pong => return Ok(()),
            Err(_) => {
                socket.send(Message::text("ping")).await?;
                waits_for_pong = true;
            }
            Ok(None) => return Ok(()),
            Ok(Some(message)) => {
                waits_for_pong = false;
                // Kinds of a newer server are no reason to stop listening.
                if let Message::Text(text) = message?
                    && let Ok(event) = serde_json::from_str(&text)
                {
                    out.send(Notice::Event(event)).await?;
                }
            }
        }
    }
}
