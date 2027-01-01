//! A TURN server within the test, in place of the one of Cloudflare.

use anone_peer::Ice;
use std::{
    net::{IpAddr, SocketAddr, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use turn::{
    auth::{AuthHandler, generate_auth_key},
    relay::relay_static::RelayAddressGeneratorStatic,
    server::{
        Server,
        config::{ConnConfig, ServerConfig},
    },
};
use webrtc_util::vnet::net::Net;

pub const NAME: &str = "anone";
pub const WORD: &str = "the word";

pub struct Relay {
    pub at: SocketAddr,
    /// How often someone has asked for something with the right name.
    asked: Arc<AtomicUsize>,
    _server: Server,
}

struct Door(Arc<AtomicUsize>);

impl AuthHandler for Door {
    fn auth_handle(&self, name: &str, realm: &str, _: SocketAddr) -> Result<Vec<u8>, turn::Error> {
        if name != NAME {
            return Err(turn::Error::ErrFakeErr);
        }
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(generate_auth_key(name, realm, WORD))
    }
}

/// The address of this PC in its network. Nothing is sent for that.
pub fn own_address() -> IpAddr {
    let socket = UdpSocket::bind("0.0.0.0:0").unwrap();
    socket.connect("192.0.2.1:9").unwrap();
    socket.local_addr().unwrap().ip()
}

impl Relay {
    /// At any port that is free with 0.
    pub async fn open(port: u16) -> Self {
        let ip = own_address();
        let conn = Arc::new(tokio::net::UdpSocket::bind((ip, port)).await.unwrap());
        let at = conn.local_addr().unwrap();
        let asked = Arc::new(AtomicUsize::new(0));
        let relay_addr_generator = Box::new(RelayAddressGeneratorStatic {
            relay_address: ip,
            address: ip.to_string(),
            net: Arc::new(Net::new(None)),
        });
        let config = ServerConfig {
            conn_configs: vec![ConnConfig { conn, relay_addr_generator }],
            realm: "anone.test".into(),
            auth_handler: Arc::new(Door(asked.clone())),
            channel_bind_timeout: Duration::ZERO,
            alloc_close_notify: None,
        };
        Self { at, asked, _server: Server::new(config).await.unwrap() }
    }

    #[allow(dead_code)]
    pub fn ice(&self, word: &str) -> Ice {
        let urls = ["turn:{}?transport=udp", "turn:{}?transport=tcp", "turns:{}?transport=tcp"];
        Ice {
            urls: urls.map(|url| url.replace("{}", &self.at.to_string())).into(),
            username: Some(NAME.into()),
            credential: Some(word.into()),
        }
    }

    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::Relaxed)
    }
}
