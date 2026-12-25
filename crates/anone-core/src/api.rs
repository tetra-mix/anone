use crate::types::*;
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
    fn from(error: reqwest::Error) -> Self {
        if error.is_decode() { Self::Protocol } else { Self::Offline }
    }
}

/// The server, for one person.
#[derive(Clone)]
pub struct Api {
    http: Client,
    base: Arc<str>,
    token: Arc<str>,
    revision: Arc<AtomicU64>,
}

impl Api {
    pub fn new(base: &str, token: &str) -> Self {
        Self { http: client(), base: base.trim_end_matches('/').into(), token: token.into(), revision: Arc::default() }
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

    pub async fn create_invite(&self) -> Result<Invite, Error> {
        self.call(Method::POST, "/v1/invites", ()).await
    }

    pub async fn redeem_invite(&self, code: &str) -> Result<(), Error> {
        self.call(Method::POST, "/v1/friends", json!({ "code": code })).await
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

    pub async fn set_worn(&self, visit: Uuid, worn: bool) -> Result<(), Error> {
        self.call(Method::PATCH, &format!("/v1/memories/{visit}"), json!({ "worn": worn })).await
    }

    pub async fn set_look(&self, mascot: Uuid, look: &Look) -> Result<(), Error> {
        self.call(Method::PUT, &format!("/v1/mascots/{mascot}/look"), json!({ "look": look })).await
    }

    pub async fn act(&self, mascot: Uuid, visit: Uuid, action: VisitAction) -> Result<Visit, Error> {
        let path = format!("/v1/mascots/{mascot}/visits/{visit}/actions");
        self.call(Method::POST, &path, json!({ "action": action })).await
    }

    pub async fn give_pin(&self, mascot: Uuid, visit: Uuid, pin: Pin) -> Result<Visit, Error> {
        self.call(Method::PUT, &format!("/v1/mascots/{mascot}/visits/{visit}/pin"), json!({ "pin": pin })).await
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

    async fn call<T: DeserializeOwned>(&self, method: Method, path: &str, body: impl Serialize) -> Result<T, Error> {
        let mut request = self
            .http
            .request(method.clone(), format!("{}{path}", self.base))
            .header("authorization", self.authorization());
        if method != Method::GET {
            request = request.json(&body);
        }
        let response = request.send().await?;
        let revision = response.headers().get(REVISION_HEADER).and_then(|v| v.to_str().ok()?.parse().ok());
        if let Some(revision) = revision {
            self.revision.fetch_max(revision, Ordering::Relaxed);
        }
        let status = response.status();
        if status.is_success() {
            return Ok(response.json().await?);
        }
        match response.json::<ApiError>().await {
            Ok(error) => Err(Error::Refused(error.code)),
            Err(_) if status == StatusCode::NOT_FOUND => Err(Error::Protocol),
            // Something between us and the server answered.
            Err(_) => Err(Error::Offline),
        }
    }
}

fn client() -> Client {
    Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .build()
        .expect("the system has TLS")
}
