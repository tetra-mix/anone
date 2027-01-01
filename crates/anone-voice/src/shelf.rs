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
    /// Who has put it in this format is in `apps/desktop/public/licenses/models.txt`.
    pub made_by: &'static str,
    /// In the words of the license, and nothing of ours.
    pub terms: &'static str,
    pub terms_page: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    /// Of one fixed version, which nobody can change.
    pub url: &'static str,
    /// It is good enough to find what to say to its person, and not only the words for it. See [`crate::reply`].
    pub replies: bool,
}

/// The first is the one to suggest.
pub const OFFERS: &[Offer] = &[
    Offer {
        id: "sarashina2.2-1b-instruct-q4_k_m",
        name: "sarashina2.2 1B",
        made_by: "SB Intuitions",
        terms: "MIT License",
        terms_page: "https://huggingface.co/sbintuitions/sarashina2.2-1b-instruct-v0.1/blob/main/LICENSE",
        bytes: 931_179_392,
        sha256: "750b883784931cb65c8cf4ce105e78629a906e10ba6dc6eccc5c96999221d0c2",
        url: "https://huggingface.co/mmnga/sarashina2.2-1b-instruct-v0.1-gguf/resolve/cd8b02dcc14f38a5101171f304ab269d514fafd4/sarashina2.2-1b-instruct-v0.1-Q4_K_M.gguf",
        replies: true,
    },
    Offer {
        id: "sarashina2.2-3b-instruct-q4_k_m",
        name: "sarashina2.2 3B",
        made_by: "SB Intuitions",
        terms: "MIT License",
        terms_page: "https://huggingface.co/sbintuitions/sarashina2.2-3b-instruct-v0.1/blob/main/LICENSE",
        bytes: 2_066_390_112,
        sha256: "d96f4d98eb528df26e8bc09ab81a1d165be4fce67616739e65980bed9038f0f2",
        url: "https://huggingface.co/mmnga/sarashina2.2-3b-instruct-v0.1-gguf/resolve/31d771319b04032f33e0d9d860f3984ea4812154/sarashina2.2-3b-instruct-v0.1-Q4_K_M.gguf",
        replies: true,
    },
    Offer {
        id: "gemma-3-270m-it-q8_0",
        name: "Gemma 3 270M",
        made_by: "Google",
        terms: "Gemma is provided under and subject to the Gemma Terms of Use found at gemma.ai/resources/terms",
        terms_page: "https://gemma.ai/resources/terms",
        bytes: 291_545_600,
        sha256: "0ef57d2c838458a1952664260dcba38e5bdda37494f3af732f06e4add24068e3",
        url: "https://huggingface.co/ggml-org/gemma-3-270m-it-GGUF/resolve/e7647be17ae1108f2f605ed061ca0608b171afff/gemma-3-270m-it-Q8_0.gguf",
        replies: false,
    },
    Offer {
        id: "lfm2.5-1.2b-jp-202606-q4_k_m",
        name: "LFM2.5 1.2B JP",
        made_by: "Liquid AI",
        terms: "LFM Open License v1.0",
        terms_page: "https://huggingface.co/LiquidAI/LFM2.5-1.2B-JP-202606-GGUF/blob/main/LICENSE",
        bytes: 730_894_624,
        sha256: "23d4d4060cb06463563f6e8644bbbc7d1cb0bfe4cf21d5edf3ccc6f515fd44bb",
        url: "https://huggingface.co/LiquidAI/LFM2.5-1.2B-JP-202606-GGUF/resolve/448ba3f7d408c2f5c32cec8038612f7c1ed9f054/LFM2.5-1.2B-JP-202606-Q4_K_M.gguf",
        replies: false,
    },
    Offer {
        id: "sarashina2.2-0.5b-instruct-q4_k_m",
        name: "sarashina2.2 0.5B",
        made_by: "SB Intuitions",
        terms: "MIT License",
        terms_page: "https://huggingface.co/sbintuitions/sarashina2.2-0.5b-instruct-v0.1/blob/main/LICENSE",
        bytes: 528_204_672,
        sha256: "bb03044eff8f15f6517c568312ee4b6b84945e3bd177e81beb4e2d4baa83cdff",
        url: "https://huggingface.co/mmnga/sarashina2.2-0.5b-instruct-v0.1-gguf/resolve/5c71186a7a57b8c0325dec70ba2f295303effcd8/sarashina2.2-0.5b-instruct-v0.1-Q4_K_M.gguf",
        replies: false,
    },
];

/// Not for words, but to tell what a text means, so that a mascot also remembers what is said in other words. How sure it has to be
/// is in `anone-mind`, and only right for this one.
pub const READER: Offer = Offer {
    id: "ruri-v3-70m-q8_0",
    name: "Ruri v3 70M",
    made_by: "名古屋大学",
    terms: "Apache License, Version 2.0",
    terms_page: "https://www.apache.org/licenses/LICENSE-2.0",
    bytes: 76_963_296,
    sha256: "3dc786fd87275ff9877408ee1d1958eac228e5251f01682a0e9a59663efef893",
    url: "https://huggingface.co/keisuke-miyako/ruri-v3-70m-gguf-q8_0/resolve/66a89b38ca2ff2baa4526b70c654d4dafd541c68/ruri-v3-70m-Q8_0.gguf",
    replies: false,
};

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

    /// Takes away what an older version has put here and nobody uses any more.
    pub async fn tidy(&self) {
        for name in ["clip-vit-b32-vision-q8.onnx", "clip-vit-b32-vision-q8.part"] {
            let _ = fs::remove_file(self.folder.join(name)).await;
        }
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
            loop {
                let bytes = match answer.chunk().await {
                    Ok(Some(bytes)) => bytes,
                    Ok(None) => break,
                    Err(error) => {
                        // What was given to it may still be on its way to the disk, and the next time begins with what is there.
                        to.flush().await?;
                        return Err(error.into());
                    }
                };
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
