//! What the server would say to someone whom it does not know. So whoever has no friends yet needs no server and no account,
//! and the rest of the app does not notice.

use crate::types::*;
use reqwest::Method;
use serde_json::{Value, json};
use std::{
    sync::{Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

/// Nobody else can have the mascot, so it could be for good. The engine looks at the clock to see whether the PC slept.
const LEASE_MS: u64 = 60 * 60 * 1000;

pub struct Alone(Mutex<(Me, u64)>);

impl Alone {
    pub fn new(me: Me) -> Self {
        Self(Mutex::new((me, 1)))
    }

    /// The answer, and the revision after it.
    pub fn answer(&self, method: &Method, path: &str, body: &Value) -> (Result<Value, ErrorCode>, u64) {
        let mut home = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (me, revision) = &mut *home;
        let end = path.rsplit('/').next().unwrap_or_default();
        let answer = match (method.as_str(), end) {
            ("GET", "state") => {
                let server_time =
                    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64);
                Ok(json!(State {
                    protocol: PROTOCOL,
                    revision: *revision,
                    server_time,
                    me: me.clone(),
                    friends: Vec::new(),
                    visits: Vec::new(),
                    memories: Vec::new(),
                    tales: Vec::new(),
                }))
            }
            ("POST", "claim" | "renew") => Ok(json!(Lease {
                epoch: 1,
                valid_for_ms: LEASE_MS,
                renew_after_ms: LEASE_MS / 2,
                mood: None,
                errand: None,
            })),
            ("PUT", "look") => match serde_json::from_value(body["look"].clone()) {
                Ok(look) => {
                    me.look = Some(look);
                    *revision += 1;
                    Ok(Value::Null)
                }
                Err(_) => Err(ErrorCode::Invalid),
            },
            ("GET", "turns") => Ok(json!(Turns { turns: Vec::new() })),
            ("POST", "release") | ("PUT", "lived") | ("DELETE", "turns") => Ok(Value::Null),
            // There is nobody to visit, and nobody to answer but the head on this PC.
            _ => Err(ErrorCode::Unavailable),
        };
        (answer, *revision)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Api, Engine, Error, Place, Scene, Stage, types::*};
    use std::{collections::BTreeMap, time::Duration};
    use tokio::{sync::mpsc, time::timeout};
    use uuid::Uuid;

    struct Shown(mpsc::UnboundedSender<Scene>);

    impl Stage for Shown {
        fn show(&mut self, scene: &Scene) {
            let _ = self.0.send(scene.clone());
        }
    }

    #[tokio::test]
    async fn a_mascot_lives_here_without_a_server() {
        let mascot = Uuid::new_v4();
        let me = Me {
            user_id: Uuid::new_v4(),
            name: "レン".into(),
            mascot_id: mascot,
            mascot_name: "ポポ".into(),
            look: None,
            nature: Nature::default(),
            fondness: Fondness::default(),
            loose: false,
            rest_until: None,
            remembers: None,
            answers_by: None,
        };
        let (tell, mut shown) = mpsc::unbounded_channel();
        let engine = Engine::start(Api::alone(me), Shown(tell));
        let mut next = async || timeout(Duration::from_secs(5), shown.recv()).await.unwrap().unwrap();
        let scene = next().await;
        assert_eq!((scene.actors[0].mascot_id, scene.actors[0].place), (mascot, Place::Own));
        assert!(engine.view().borrow().online);

        let look = Look {
            version: 2,
            character_id: CHARACTER.into(),
            parts: BTreeMap::new(),
            morphs: BTreeMap::new(),
            materials: BTreeMap::new(),
            accessories: BTreeMap::new(),
        };
        engine.api().set_look(mascot, &look).await.unwrap();
        engine.refresh().await;
        assert_eq!(next().await.actors[0].look, Some(look));

        let refused = engine.api().create_invite().await;
        assert!(matches!(refused, Err(Error::Refused(ErrorCode::Unavailable))));
        engine.stop().await;
        assert!(next().await.actors.is_empty());
    }
}
