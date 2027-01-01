//! Where the models are kept. None gets here unless the person has asked for it, knowing how big it is, whose it is and on what terms.

use sha2::{Digest, Sha256};
use std::{
    io,
    path::{Path, PathBuf},
};
use tokio::{
    fs,
    io::{AsyncReadExt, AsyncWriteExt},
};

/// A model that one can get, with all that the person should know first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    /// It stays the same, and is the name of the file, too.
    pub id: &'static str,
    pub name: &'static str,
    pub made_by: &'static str,
    /// Who has put it in this format, and where it comes from.
    pub page: &'static str,
    pub terms: &'static str,
    pub terms_page: &'static str,
    pub bytes: u64,
    /// In memory, while it is in use.
    pub needs_mb: u32,
    pub sha256: &'static str,
    /// Of one fixed version, which nobody can change.
    pub url: &'static str,
}

/// The first is the one to suggest.
pub const OFFERS: &[Offer] = &[
    Offer {
        id: "sarashina2.2-0.5b-instruct-q4_k_m",
        name: "sarashina2.2 0.5B",
        made_by: "SB Intuitions（GGUF への変換: mmnga）",
        page: "https://huggingface.co/mmnga/sarashina2.2-0.5b-instruct-v0.1-gguf",
        terms: "MIT License",
        terms_page: "https://huggingface.co/sbintuitions/sarashina2.2-0.5b-instruct-v0.1/blob/main/LICENSE",
        bytes: 528_204_672,
        needs_mb: 900,
        sha256: "bb03044eff8f15f6517c568312ee4b6b84945e3bd177e81beb4e2d4baa83cdff",
        url: "https://huggingface.co/mmnga/sarashina2.2-0.5b-instruct-v0.1-gguf/resolve/5c71186a7a57b8c0325dec70ba2f295303effcd8/sarashina2.2-0.5b-instruct-v0.1-Q4_K_M.gguf",
    },
    Offer {
        id: "lfm2.5-1.2b-jp-q4_k_m",
        name: "LFM2.5 1.2B JP",
        made_by: "Liquid AI",
        page: "https://huggingface.co/LiquidAI/LFM2.5-1.2B-JP-GGUF",
        terms: "LFM Open License v1.0（年間売上 1,000 万ドル以上の組織は商用利用できません）",
        terms_page: "https://huggingface.co/LiquidAI/LFM2.5-1.2B-JP-GGUF/blob/main/LICENSE",
        bytes: 730_895_296,
        needs_mb: 1_300,
        sha256: "608beed14e975a4edd8932c42ac3e64cf1c97da4ee2c5f2c7b6bfbcdb1a90680",
        url: "https://huggingface.co/LiquidAI/LFM2.5-1.2B-JP-GGUF/resolve/170ae1cecf0e74b0b25bd704047160fba9f613c6/LFM2.5-1.2B-JP-Q4_K_M.gguf",
    },
];

#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    #[error("the file could not be written")]
    Disk(#[from] io::Error),
    /// What is there stays, and it goes on from there the next time.
    #[error("the connection broke off")]
    Line(#[from] reqwest::Error),
    #[error("they do not have it any more")]
    Gone,
    /// It is not what it should be, so it was thrown away.
    #[error("it is not the right file")]
    Wrong,
}

pub struct Shelf {
    folder: PathBuf,
}

impl Shelf {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn file(&self, offer: &Offer) -> PathBuf {
        self.folder.join(format!("{}.gguf", offer.id))
    }

    /// A download that is not complete, or not checked yet.
    fn part(&self, offer: &Offer) -> PathBuf {
        self.folder.join(format!("{}.part", offer.id))
    }

    /// Whether it is here, without a look at what is in there.
    pub fn has(&self, offer: &Offer) -> bool {
        std::fs::metadata(self.file(offer)).is_ok_and(|file| file.len() == offer.bytes)
    }

    /// The file, for a `Helper`, if it is really what it should be. That takes about a second, so once after the start is enough.
    pub async fn open(&self, offer: &Offer) -> Option<PathBuf> {
        let file = self.file(offer);
        (self.has(offer) && hash(&file).await.ok()? == offer.sha256).then_some(file)
    }

    /// Gets it. Only call this once the person has said yes to this offer. To stop, drop it: the next time it goes on from there.
    /// `progress` gets the number of bytes that are here.
    pub async fn fetch(
        &self,
        client: &reqwest::Client,
        offer: &Offer,
        mut progress: impl FnMut(u64),
    ) -> Result<PathBuf, FetchError> {
        let (file, part) = (self.file(offer), self.part(offer));
        if let Some(file) = self.open(offer).await {
            return Ok(file);
        }
        fs::create_dir_all(&self.folder).await?;
        let mut has = fs::metadata(&part).await.map_or(0, |part| part.len());
        if has > offer.bytes {
            fs::remove_file(&part).await?;
            has = 0;
        }
        if has < offer.bytes {
            let mut ask = client.get(offer.url);
            if has > 0 {
                ask = ask.header(reqwest::header::RANGE, format!("bytes={has}-"));
            }
            let mut answer = ask.send().await?;
            if answer.status().is_client_error() {
                return Err(FetchError::Gone);
            }
            answer = answer.error_for_status()?;
            // Some send all of it again whatever one asks for.
            let goes_on = answer.status() == reqwest::StatusCode::PARTIAL_CONTENT;
            if !goes_on {
                has = 0;
            }
            let mut to =
                fs::OpenOptions::new().create(true).write(true).append(goes_on).truncate(!goes_on).open(&part).await?;
            progress(has);
            while let Some(bytes) = answer.chunk().await? {
                has += bytes.len() as u64;
                if has > offer.bytes {
                    break;
                }
                to.write_all(&bytes).await?;
                progress(has);
            }
            to.flush().await?;
            to.sync_all().await?;
        }
        if has < offer.bytes {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
        }
        if has > offer.bytes || hash(&part).await? != offer.sha256 {
            fs::remove_file(&part).await?;
            return Err(FetchError::Wrong);
        }
        fs::rename(&part, &file).await?;
        Ok(file)
    }

    /// The model and all that is left of it. End its `Helper` first.
    pub async fn remove(&self, offer: &Offer) -> io::Result<()> {
        for file in [self.file(offer), self.part(offer)] {
            match fs::remove_file(file).await {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }
}

async fn hash(file: &Path) -> io::Result<String> {
    let mut file = fs::File::open(file).await?;
    let mut hash = Sha256::new();
    let mut some = vec![0; 1 << 20];
    loop {
        match file.read(&mut some).await? {
            0 => return Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()),
            n => hash.update(&some[..n]),
        }
    }
}
