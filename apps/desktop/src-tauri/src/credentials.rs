use anone_core::types::Account;
use keyring::Entry;

const SERVICE: &str = "dev.tetra-mix.anone";

/// Keeps the account in the system's store. false: there is none, and it lasts until the app is closed. It is never
/// written to a plain file.
pub async fn save(profile: &str, account: &Account) -> bool {
    let secret = serde_json::to_string(account).expect("an account is plain data");
    with(profile, move |entry| entry.set_password(&secret)).await.is_some()
}

pub async fn load(profile: &str) -> Option<Account> {
    serde_json::from_str(&with(profile, |entry| entry.get_password()).await?).ok()
}

pub async fn forget(profile: &str) {
    with(profile, |entry| entry.delete_credential()).await;
}

/// The store may ask the person for permission, so it gets a thread of its own.
async fn with<T: Send + 'static>(
    profile: &str,
    action: impl FnOnce(&Entry) -> keyring::Result<T> + Send + 'static,
) -> Option<T> {
    let profile = profile.to_owned();
    tauri::async_runtime::spawn_blocking(move || match Entry::new(SERVICE, &profile).and_then(|e| action(&e)) {
        Ok(value) => Some(value),
        Err(keyring::Error::NoEntry) => None,
        Err(error) => {
            eprintln!("the credential store failed: {error}");
            None
        }
    })
    .await
    .ok()
    .flatten()
}
