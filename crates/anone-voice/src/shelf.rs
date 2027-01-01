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
        id: "gemma-3-270m-it-q8_0",
        name: "Gemma 3 270M",
        made_by: "Google（GGUF への変換: ggml-org）",
        page: "https://huggingface.co/ggml-org/gemma-3-270m-it-GGUF",
        terms: "Gemma Terms of Use（使ってはいけない用途の決まりがあります）。Gemma is provided under and subject to the Gemma Terms of Use found at ai.google.dev/gemma/terms",
        terms_page: "https://ai.google.dev/gemma/terms",
        bytes: 291_545_600,
        needs_mb: 400,
        sha256: "0ef57d2c838458a1952664260dcba38e5bdda37494f3af732f06e4add24068e3",
        url: "https://huggingface.co/ggml-org/gemma-3-270m-it-GGUF/resolve/e7647be17ae1108f2f605ed061ca0608b171afff/gemma-3-270m-it-Q8_0.gguf",
    },
    Offer {
        id: "lfm2.5-1.2b-jp-202606-q4_k_m",
        name: "LFM2.5 1.2B JP",
        made_by: "Liquid AI",
        page: "https://huggingface.co/LiquidAI/LFM2.5-1.2B-JP-202606-GGUF",
        terms: "LFM Open License v1.0（年間売上 1,000 万ドル以上の組織は商用利用できません）",
        terms_page: "https://huggingface.co/LiquidAI/LFM2.5-1.2B-JP-202606-GGUF/blob/main/LICENSE",
        bytes: 730_894_624,
        needs_mb: 800,
        sha256: "23d4d4060cb06463563f6e8644bbbc7d1cb0bfe4cf21d5edf3ccc6f515fd44bb",
        url: "https://huggingface.co/LiquidAI/LFM2.5-1.2B-JP-202606-GGUF/resolve/448ba3f7d408c2f5c32cec8038612f7c1ed9f054/LFM2.5-1.2B-JP-202606-Q4_K_M.gguf",
    },
    Offer {
        id: "sarashina2.2-0.5b-instruct-q4_k_m",
        name: "sarashina2.2 0.5B",
        made_by: "SB Intuitions（GGUF への変換: mmnga）",
        page: "https://huggingface.co/mmnga/sarashina2.2-0.5b-instruct-v0.1-gguf",
        terms: "MIT License",
        terms_page: "https://huggingface.co/sbintuitions/sarashina2.2-0.5b-instruct-v0.1/blob/main/LICENSE",
        bytes: 528_204_672,
        needs_mb: 700,
        sha256: "bb03044eff8f15f6517c568312ee4b6b84945e3bd177e81beb4e2d4baa83cdff",
        url: "https://huggingface.co/mmnga/sarashina2.2-0.5b-instruct-v0.1-gguf/resolve/5c71186a7a57b8c0325dec70ba2f295303effcd8/sarashina2.2-0.5b-instruct-v0.1-Q4_K_M.gguf",
    },
];

/// Not for words: it tells what can be seen on a picture, for `anone_sense::Clip`.
pub const PICTURES: Offer = Offer {
    id: "clip-vit-b32-vision-q8",
    name: "CLIP ViT-B/32",
    made_by: "OpenAI（ONNX への変換: Xenova）",
    page: "https://huggingface.co/Xenova/clip-vit-base-patch32",
    terms: "MIT License",
    terms_page: "https://github.com/openai/CLIP/blob/main/LICENSE",
    bytes: 89_117_001,
    needs_mb: 220,
    sha256: "583fd1110a514667812fee7d684952aaf82a99b959760c8d7dca7e0ab9839299",
    url: "https://huggingface.co/Xenova/clip-vit-base-patch32/resolve/6b7c523703ae26e39be4b03774966f8571c7f523/onnx/vision_model_quantized.onnx",
};

/// Not for words, but to tell what a text means, so that a mascot also remembers what is said in other words. How sure it has to be
/// is in `anone-mind`, and only right for this one.
pub const READER: Offer = Offer {
    id: "ruri-v3-70m-q8_0",
    name: "Ruri v3 70M",
    made_by: "名古屋大学（GGUF への変換: keisuke-miyako）",
    page: "https://huggingface.co/keisuke-miyako/ruri-v3-70m-gguf-q8_0",
    terms: "Apache License 2.0",
    terms_page: "https://huggingface.co/cl-nagoya/ruri-v3-70m",
    bytes: 76_963_296,
    needs_mb: 150,
    sha256: "3dc786fd87275ff9877408ee1d1958eac228e5251f01682a0e9a59663efef893",
    url: "https://huggingface.co/keisuke-miyako/ruri-v3-70m-gguf-q8_0/resolve/66a89b38ca2ff2baa4526b70c654d4dafd541c68/ruri-v3-70m-Q8_0.gguf",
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
        let ending = if offer.url.ends_with(".onnx") { "onnx" } else { "gguf" };
        self.folder.join(format!("{}.{ending}", offer.id))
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
