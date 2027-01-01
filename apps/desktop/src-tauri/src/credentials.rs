use anone_core::{Key, types::Account};
use keyring::Entry;

use crate::log;

const SERVICE: &str = "dev.tetra-mix.anone";

/// Keeps the account in the system's store. false: there is none, and it lasts until the app is closed. It is never
/// written to a plain file.
pub async fn save(profile: &str, account: &Account) -> bool {
    let secret = serde_json::to_string(account).expect("an account is plain data");
    with(profile, move |entry| entry.set_password(&secret)).await.is_ok()
}

/// The store has failed. There may be an account in it or not.
pub struct Unreadable;

pub async fn load(profile: &str) -> Result<Option<Account>, Unreadable> {
    let Some(secret) = with(profile, |entry| entry.get_password()).await? else { return Ok(None) };
    serde_json::from_str(&secret).map(Some).map_err(|_| Unreadable)
}

/// And the key of this PC with it, which nobody knows any more then.
pub async fn forget(profile: &str) {
    let _ = with(profile, |entry| entry.delete_credential()).await;
    let _ = with(&key_of(profile), |entry| entry.delete_credential()).await;
}

fn key_of(profile: &str) -> String {
    format!("{profile}.key")
}

/// By which other PCs reach this one. It is made the first time. None: it could not be read or kept. What is there is not written
/// over then, because friends could know it already.
pub async fn key(profile: &str) -> Option<Key> {
    let entry = key_of(profile);
    match with(&entry, |entry| entry.get_password()).await {
        Ok(Some(secret)) => match serde_json::from_str(&secret) {
            Ok(bytes) => Some(Key::from_bytes(&bytes)),
            Err(_) => {
                log::note("the key of this PC makes no sense");
                None
            }
        },
        Ok(None) => {
            let key = Key::generate();
            let secret = serde_json::to_string(&key.to_bytes()).expect("they are numbers");
            with(&entry, move |entry| entry.set_password(&secret)).await.ok().map(|_| key)
        }
        Err(Unreadable) => None,
    }
}

/// None: there is no such entry. The store may ask the person for permission, so it gets a thread of its own.
async fn with<T: Send + 'static>(
    profile: &str,
    action: impl FnOnce(&Entry) -> keyring::Result<T> + Send + 'static,
) -> Result<Option<T>, Unreadable> {
    let profile = profile.to_owned();
    tauri::async_runtime::spawn_blocking(move || match Entry::new(SERVICE, &profile).and_then(|e| action(&e)) {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => {
            // Only its kind: some errors have the secret in them.
            log::note(&format!("the credential store failed: {error}"));
            Err(Unreadable)
        }
    })
    .await
    .unwrap_or(Err(Unreadable))
}
