//! A relay of iroh within the test. It lets in whoever knows the word.

use iroh_relay::server::{Access, AccessControl, ClientRequest, RelayConfig, Server, ServerConfig};
use std::{
    net::{Ipv4Addr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

pub const WORD: &str = "the word";

pub struct Relay {
    #[allow(dead_code)]
    pub url: String,
    came: Arc<AtomicUsize>,
    server: Server,
}

#[derive(Debug)]
struct Door(Arc<AtomicUsize>);

impl AccessControl for Door {
    async fn on_connect(&self, request: &ClientRequest) -> Access {
        if request.auth_token().as_deref() != Some(WORD) {
            return Access::Deny { reason: None };
        }
        self.0.fetch_add(1, Ordering::Relaxed);
        Access::Allow
    }
}

impl Relay {
    /// At any port that is free with 0.
    pub async fn open(port: u16) -> Self {
        let came = Arc::new(AtomicUsize::new(0));
        let mut relay = RelayConfig::new(SocketAddr::from((Ipv4Addr::LOCALHOST, port)));
        relay.access = Arc::new(Door(came.clone()));
        let mut config = ServerConfig::default();
        config.relay = Some(relay);
        let server = Server::spawn(config).await.unwrap();
        Self { url: format!("http://{}", server.http_addr().unwrap()), came, server }
    }

    /// For all tests of this process. It lasts longer than the runtime of any of them.
    #[allow(dead_code)]
    pub fn stays(port: u16) -> Self {
        let (opened, relay) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
            runtime.block_on(async {
                opened.send(Self::open(port).await).unwrap();
                std::future::pending::<()>().await;
            });
        });
        relay.recv().unwrap()
    }

    /// How often someone has come in.
    #[allow(dead_code)]
    pub fn came(&self) -> usize {
        self.came.load(Ordering::Relaxed)
    }

    #[allow(dead_code)]
    pub async fn close(self) {
        self.server.shutdown().await.unwrap();
    }
}
