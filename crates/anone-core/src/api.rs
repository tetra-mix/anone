use crate::{alone::Alone, types::*};
use anone_peer::{Key, Station};
use reqwest::{Client, Method, StatusCode};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::sync::watch;
use uuid::Uuid;

#[derive(Clone, Debug, thiserror::Error)]
pub enum Error {
    #[error("the server refused: {0:?}")]
    Refused(ErrorCode),
    #[error("the server cannot be reached")]
    Offline,
    #[error("the server speaks another version")]
    Protocol,
}

impl From<reqwest::Error> for Error {
    fn from(_: reqwest::Error) -> Self {
        Self::Offline
    }
}

/// The server, for one person.
#[derive(Clone)]
pub struct Api {
    http: Client,
    base: Arc<str>,
    token: Arc<str>,
    revision: Arc<AtomicU64>,
    is_head: bool,
    /// Who answers instead of the server, for someone who has not registered.
    alone: Option<Arc<Alone>>,
    relay_only: watch::Sender<bool>,
    /// Where other PCs reach this one, once it has a key.
    station: watch::Sender<Option<Station>>,
}

impl Api {
    pub fn new(base: &str, token: &str) -> Self {
        Self {
            http: client(),
            base: base.trim_end_matches('/').into(),
            token: token.into(),
            revision: Arc::default(),
            is_head: false,
            alone: None,
            relay_only: watch::Sender::new(true),
            station: watch::Sender::default(),
        }
    }

    /// For someone who lives here with their mascot and has no friends yet. Nothing ever goes to a server.
    pub fn alone(me: Me) -> Self {
        Self { alone: Some(Arc::new(Alone::new(me))), is_head: true, ..Self::new("", "") }
    }

    pub(crate) fn is_alone(&self) -> bool {
        self.alone.is_some()
    }

    /// The app thinks for the mascot itself. From its next connection on, the server does not do that any more, and with an app
    /// that does not say so it begins again.
    pub fn with_own_head(self) -> Self {
        Self { is_head: true, ..self }
    }

    /// Whether other PCs are only ever reached by way of a relay, so that they do not learn the address of this one. So it is
    /// until this says otherwise. Connections begin anew when it changes. When the relay is out of reach there is no visit. The server
    /// is not told.
    pub fn use_relay_only(&self, on: bool) {
        self.relay_only.send_if_modified(|now| std::mem::replace(now, on) != on);
    }

    pub(crate) fn relay_only(&self) -> watch::Receiver<bool> {
        self.relay_only.subscribe()
    }

    /// From now on this PC can be reached with iroh, by this key. The server only hears of the public half. Without a key
    /// there are no visits.
    pub fn use_key(&self, key: Key) {
        self.station.send_replace(Some(Station::new(key)));
    }

    pub(crate) fn station(&self) -> watch::Receiver<Option<Station>> {
        self.station.subscribe()
    }

    /// Whether a code could be used to start with. That does not use it.
    pub async fn check_code(base: &str, code: &str) -> Result<(), Error> {
        Self::new(base, "").call(Method::POST, "/v1/codes/check", json!({ "code": code })).await
    }

    /// Makes a new account. The same again is the same account, so it may be asked for again when no answer came.
    pub async fn join(base: &str, account: &NewAccount) -> Result<Account, Error> {
        Self::new(base, "").call(Method::POST, "/v1/accounts", account).await
    }

    /// The highest revision the server has mentioned.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    pub async fn state(&self) -> Result<State, Error> {
        let state: State = self.call(Method::GET, "/v1/state", ()).await?;
        if state.protocol == PROTOCOL { Ok(state) } else { Err(Error::Protocol) }
    }

    /// The server forgets this person, their mascot and their friends, for good.
    pub async fn leave(&self) -> Result<(), Error> {
        self.call(Method::DELETE, "/v1/me", ()).await
    }

    pub async fn create_invite(&self) -> Result<Invite, Error> {
        self.call(Method::POST, "/v1/invites", ()).await
    }

    pub async fn redeem_invite(&self, code: &str) -> Result<(), Error> {
        self.call(Method::POST, "/v1/friends", json!({ "code": code })).await
    }

    /// Which friends have their app open right now. A server from before does not know.
    pub async fn friends_online(&self) -> Result<Vec<Uuid>, Error> {
        let Online { online } = self.call(Method::GET, "/v1/friends/online", ()).await?;
        Ok(online)
    }

    pub async fn set_receive(&self, friend: Uuid, receive: Receive) -> Result<(), Error> {
        self.call(Method::PATCH, &format!("/v1/friends/{friend}"), json!({ "receive": receive })).await
    }

    /// Gives the own mascot something to say to a friend.
    pub async fn set_note(&self, friend: Uuid, note: Option<&str>) -> Result<(), Error> {
        self.call(Method::PUT, &format!("/v1/friends/{friend}/note"), json!({ "note": note })).await
    }

    /// Whether mascots recall earlier conversations with this person.
    pub async fn remember(&self, on: bool) -> Result<(), Error> {
        self.call(Method::PUT, "/v1/remembers", json!({ "on": on })).await
    }

    /// Whether mascots may come today.
    pub async fn rest(&self, on: bool) -> Result<(), Error> {
        self.call(Method::PUT, "/v1/rest", json!({ "on": on })).await
    }

    pub async fn unfriend(&self, friend: Uuid) -> Result<(), Error> {
        self.call(Method::DELETE, &format!("/v1/friends/{friend}"), ()).await
    }

    pub async fn set_look(&self, mascot: Uuid, look: &Look) -> Result<(), Error> {
        self.call(Method::PUT, &format!("/v1/mascots/{mascot}/look"), json!({ "look": look })).await
    }

    pub async fn act(&self, mascot: Uuid, visit: Uuid, action: VisitAction) -> Result<Visit, Error> {
        let path = format!("/v1/mascots/{mascot}/visits/{visit}/actions");
        self.call(Method::POST, &path, json!({ "action": action })).await
    }

    /// The own mascot wants to go and see a friend. Refused with `Unavailable`, it may not know why.
    pub async fn set_out(&self, host: Uuid) -> Result<Visit, Error> {
        self.call(Method::POST, "/v1/visits", json!({ "hostId": host })).await
    }

    pub(crate) async fn link(&self, mascot: Uuid, visit: Uuid, action: LinkAction, nonce: Uuid) -> Result<(), Error> {
        let path = format!("/v1/mascots/{mascot}/visits/{visit}/actions");
        let _: Visit = self.call(Method::POST, &path, json!({ "action": action, "nonce": nonce })).await?;
        Ok(())
    }

    /// What helps this PC with one connection.
    pub(crate) async fn ways(&self, mascot: Uuid, visit: Uuid, nonce: Uuid) -> Result<Ways, Error> {
        let path = format!("/v1/mascots/{mascot}/visits/{visit}/ways");
        self.call(Method::POST, &path, json!({ "nonce": nonce })).await
    }

    /// Gives a guest something to say at home.
    pub async fn set_reply(&self, mascot: Uuid, visit: Uuid, note: &str) -> Result<Visit, Error> {
        self.call(Method::PUT, &format!("/v1/mascots/{mascot}/visits/{visit}/reply"), json!({ "note": note })).await
    }

    /// The own mascot has told this, and need not tell it again.
    pub async fn told(&self, visit: Uuid, kind: TaleKind) -> Result<(), Error> {
        let kind = serde_json::to_value(kind).expect("it is a word");
        self.call(Method::DELETE, &format!("/v1/tales/{visit}/{}", kind.as_str().unwrap_or_default()), ()).await
    }

    pub async fn claim(&self, mascot: Uuid) -> Result<Lease, Error> {
        self.call(Method::POST, &format!("/v1/mascots/{mascot}/lease/claim"), ()).await
    }

    pub async fn renew(&self, mascot: Uuid, epoch: u64) -> Result<Lease, Error> {
        self.call(Method::POST, &format!("/v1/mascots/{mascot}/lease/renew"), json!({ "epoch": epoch })).await
    }

    pub async fn release(&self, mascot: Uuid, epoch: u64) -> Result<(), Error> {
        self.call(Method::POST, &format!("/v1/mascots/{mascot}/lease/release"), json!({ "epoch": epoch })).await
    }

    /// Tells what has happened to a mascot here. The numbers only grow, so to tell them twice changes nothing.
    pub async fn lived(&self, mascot: Uuid, lived: &Lived) -> Result<(), Error> {
        self.call(Method::PUT, &format!("/v1/mascots/{mascot}/lived"), lived).await
    }

    pub async fn say(&self, turn: &SendTurn) -> Result<Turn, Error> {
        self.call(Method::POST, "/v1/turns", turn).await
    }

    /// Nobody else is to hear of the conversation that this is part of.
    pub async fn keep_secret(&self, turn: Uuid) -> Result<(), Error> {
        self.call(Method::PUT, &format!("/v1/turns/{turn}/secret"), ()).await
    }

    pub async fn turns(&self, mascot: Uuid) -> Result<Vec<Turn>, Error> {
        let Turns { turns } = self.call(Method::GET, &format!("/v1/mascots/{mascot}/turns"), ()).await?;
        Ok(turns)
    }

    pub async fn clear_turns(&self, mascot: Uuid) -> Result<(), Error> {
        self.call(Method::DELETE, &format!("/v1/mascots/{mascot}/turns"), ()).await
    }

    pub(crate) fn events_url(&self) -> String {
        // http becomes ws and https becomes wss.
        format!("ws{}/v1/events", self.base.strip_prefix("http").unwrap_or(&self.base))
    }

    pub(crate) fn authorization(&self) -> String {
        format!("Bearer {}", self.token)
    }

    /// What the server is told of who thinks for the mascot.
    pub(crate) fn brain(&self) -> Option<(&'static str, &'static str)> {
        self.is_head.then_some((BRAIN_HEADER, "local"))
    }

    async fn call<T: DeserializeOwned>(&self, method: Method, path: &str, body: impl Serialize) -> Result<T, Error> {
        if let Some(alone) = &self.alone {
            let body = serde_json::to_value(body).expect("it is plain data");
            let (answer, revision) = alone.answer(&method, path, &body);
            self.revision.fetch_max(revision, Ordering::Relaxed);
            return serde_json::from_value(answer.map_err(Error::Refused)?).map_err(|_| Error::Protocol);
        }
        let mut request = self
            .http
            .request(method.clone(), format!("{}{path}", self.base))
            .header("authorization", self.authorization());
        if let Some((name, value)) = self.brain() {
            request = request.header(name, value);
        }
        if method != Method::GET {
            request = request.json(&body);
        }
        let response = request.send().await?;
        let revision = response.headers().get(REVISION_HEADER).and_then(|v| v.to_str().ok()?.parse().ok());
        if let Some(revision) = revision {
            self.revision.fetch_max(revision, Ordering::Relaxed);
        }
        let status = response.status();
        // The line may break in the middle of it, which says nothing about the version of the server.
        let body = response.bytes().await?;
        if status.is_success() {
            return serde_json::from_slice(&body).map_err(|_| stranger(&body));
        }
        match serde_json::from_slice::<ApiError>(&body) {
            Ok(error) => Err(Error::Refused(error.code)),
            Err(_) if status == StatusCode::NOT_FOUND => Err(stranger(&body)),
            Err(_) => Err(Error::Offline),
        }
    }
}

/// Who has sent an answer that makes no sense. The server always answers in JSON. Anything else is from something between us
/// and the server, such as the page of a hotel to sign in to its network.
fn stranger(body: &[u8]) -> Error {
    match serde_json::from_slice::<serde::de::IgnoredAny>(body) {
        Ok(_) => Error::Protocol,
        Err(_) => Error::Offline,
    }
}

fn client() -> Client {
    Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .build()
        .expect("the system has TLS")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    /// What comes of an answer that is sent just like that.
    async fn after(answer: &'static str) -> Error {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let _ = socket.read(&mut [0; 4096]).await;
            let _ = socket.write_all(answer.as_bytes()).await;
        });
        Api::new(&base, "").state().await.unwrap_err()
    }

    #[tokio::test]
    async fn only_the_server_can_say_that_the_app_is_too_old() {
        let broken = "HTTP/1.1 200 OK\r\ncontent-length: 500\r\n\r\n{\"protocol\":1,";
        let hotel = "HTTP/1.1 200 OK\r\ncontent-length: 13\r\n\r\n<html></html>";
        let lost = "HTTP/1.1 404 Not Found\r\ncontent-length: 13\r\n\r\n<html></html>";
        for answer in [broken, hotel, lost] {
            assert!(matches!(after(answer).await, Error::Offline), "{answer}");
        }
        let newer = "HTTP/1.1 200 OK\r\ncontent-length: 14\r\n\r\n{\"protocol\":9}";
        assert!(matches!(after(newer).await, Error::Protocol));
        let refused = "HTTP/1.1 404 Not Found\r\ncontent-length: 53\r\n\r\n{\"code\":\"NOT_FOUND\",\"retryable\":false,\"requestId\":\"\"}";
        let error = after(refused).await;
        assert!(matches!(error, Error::Refused(ErrorCode::NotFound)), "{error:?}");
    }
}
