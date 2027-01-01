//! With a server that has one small file.

use anone_voice::{FetchError, Offer, Shelf};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{Arc, Mutex},
};

const FILE: &[u8] = b"a very small model";
const SHA256: &str = "ea522037925af871c61494f879744d8b170b97f5e3f99a7fae484d6ac87f1723";

/// Sends `FILE`, or the rest of it, and says what it was asked for.
fn server(is_cut: bool, ranges: bool) -> (&'static str, Arc<Mutex<Vec<Option<usize>>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/model.gguf", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    std::thread::spawn(move || {
        for (n, stream) in listener.incoming().enumerate() {
            let mut stream = stream.unwrap();
            let mut from = None;
            for line in BufReader::new(stream.try_clone().unwrap()).lines() {
                let line = line.unwrap().to_lowercase();
                if line.is_empty() {
                    break;
                }
                if let Some(range) = line.strip_prefix("range: bytes=") {
                    from = Some(range.trim_end_matches('-').parse().unwrap());
                }
            }
            log.lock().unwrap().push(from);
            let from = from.filter(|_| ranges);
            let rest = &FILE[from.unwrap_or(0)..];
            let status = if from.is_some() { "206 Partial Content" } else { "200 OK" };
            let head = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", rest.len());
            let sent = if is_cut && n == 0 { &rest[..5] } else { rest };
            let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(sent));
        }
    });
    (url.leak(), asked)
}

fn offer(url: &'static str, sha256: &'static str) -> Offer {
    Offer {
        id: "small",
        name: "",
        made_by: "",
        page: "",
        terms: "",
        terms_page: "",
        bytes: FILE.len() as u64,
        needs_mb: 1,
        sha256,
        url,
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("anone-shelf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().build().unwrap()
}

#[tokio::test]
async fn it_goes_on_where_the_line_broke() {
    for ranges in [true, false] {
        let (url, asked) = server(true, ranges);
        let (folder, offer) = (Folder::new(&format!("resume-{ranges}")), offer(url, SHA256));
        let shelf = Shelf::new(folder.0.clone());
        assert!(matches!(shelf.fetch(&client(), &offer, |_| {}).await, Err(FetchError::Line(_))));
        assert!(!shelf.has(&offer));
        let mut last = 0;
        let file = shelf.fetch(&client(), &offer, |bytes| last = bytes).await.unwrap();
        assert_eq!((std::fs::read(&file).unwrap(), last), (FILE.to_vec(), FILE.len() as u64));
        assert_eq!(*asked.lock().unwrap(), [None, Some(5)]);
        assert_eq!(shelf.open(&offer).await, Some(file));
        // It is here, so nobody is asked again.
        shelf.fetch(&client(), &offer, |_| {}).await.unwrap();
        assert_eq!(asked.lock().unwrap().len(), 2);
        shelf.remove(&offer).await.unwrap();
        assert!(!shelf.has(&offer));
    }
}

#[tokio::test]
async fn what_is_not_the_right_file_is_not_used() {
    let (url, _) = server(false, true);
    let (folder, wrong) = (Folder::new("wrong"), offer(url, "0000"));
    let shelf = Shelf::new(folder.0.clone());
    assert!(matches!(shelf.fetch(&client(), &wrong, |_| {}).await, Err(FetchError::Wrong)));
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 0);

    // Nor when someone has changed it later on.
    let right = offer(url, SHA256);
    let file = shelf.fetch(&client(), &right, |_| {}).await.unwrap();
    std::fs::write(&file, b"another small mode").unwrap();
    assert!(shelf.has(&right));
    assert_eq!(shelf.open(&right).await, None);
}
