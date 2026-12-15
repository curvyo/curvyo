//! A cloud's session bearer in the credential store (ADR k68q note b3, ADR 0090's `AccessToken`):
//! kept only in the system key store under `cloud-session:<origin>`, so it is bound to the origin
//! it came from, never in a file, a log or memory beyond the call that uses it.

use crate::catalogue_token::AccessToken;
use crate::credentials::{CredentialError, CredentialStore};

/// The key store account prefix; the origin that follows is not secret.
const ACCOUNT_PREFIX: &str = "cloud-session:";

fn account(origin: &str) -> String {
    format!("{ACCOUNT_PREFIX}{}", origin.to_ascii_lowercase())
}

/// The bearer kept for the cloud at `origin` (`https://host[:port]`), `None` when there is none; a
/// stored value that is not a token reads as none.
///
/// # Errors
/// [`CredentialError`] when the store cannot be read.
pub fn load_session(
    store: &CredentialStore,
    origin: &str,
) -> Result<Option<AccessToken>, CredentialError> {
    Ok(store.get(&account(origin))?.and_then(|bytes| {
        std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| AccessToken::parse(text).ok())
    }))
}

/// Keeps `token` for the cloud at `origin`, replacing an older one.
///
/// # Errors
/// [`CredentialError`] when the store refuses.
pub fn save_session(
    store: &CredentialStore,
    origin: &str,
    token: &AccessToken,
) -> Result<(), CredentialError> {
    store.set(&account(origin), token.secret_bytes())
}

/// Deletes the bearer of the cloud at `origin`; nothing happens when there is none.
///
/// # Errors
/// [`CredentialError`] when the store refuses.
pub fn forget_session(store: &CredentialStore, origin: &str) -> Result<(), CredentialError> {
    store.remove(&account(origin))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: &str = "https://cloud.lan";

    #[test]
    fn a_bearer_is_kept_per_origin_replaced_and_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let store = CredentialStore::file(dir.path(), "pass").unwrap();
        assert!(load_session(&store, ORIGIN).unwrap().is_none());
        save_session(&store, ORIGIN, &AccessToken::parse("one").unwrap()).unwrap();
        save_session(
            &store,
            "HTTPS://Cloud.LAN",
            &AccessToken::parse("two").unwrap(),
        )
        .unwrap();
        let kept = load_session(&store, ORIGIN).unwrap().unwrap();
        assert_eq!(
            kept.bearer().as_str(),
            "Bearer two",
            "the origin is lower-cased"
        );
        assert!(
            load_session(&store, "https://other.example")
                .unwrap()
                .is_none(),
            "another origin never gets it"
        );
        assert!(
            store.get("git-token:https://cloud.lan").unwrap().is_none(),
            "its own account name, not a catalogue's"
        );
        forget_session(&store, ORIGIN).unwrap();
        forget_session(&store, ORIGIN).unwrap();
        assert!(load_session(&store, ORIGIN).unwrap().is_none());
    }
}
