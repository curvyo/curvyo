//! Keeps the successor token a connector sends in `TokenRenewed` in place of the stored one
//! (`specs/yccg-cloud` criterion 80), so a pairing in use never reaches its 90 days.
//!
//! The record lives where every pairing lives, in the credential store of `device_keys`: the
//! operating system's keychain (Secret Service on Linux, the login keychain on macOS, the
//! Credential Manager on Windows) or the passphrase file. The webview never sees a token.

use curvyo_connector_core::Message;
use curvyo_connector_io::client::{CONNECT_TIMEOUT, ClientError, Connection, open_paired_on};
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::token::Token;
use tauri::AppHandle;

use crate::connector_own::store_name;
use crate::device_keys::OpenStore;

/// Where a record with a successor token goes.
pub(crate) type Keep<'a> = &'a dyn Fn(&PairingRecord);

/// `record` with `token` in place of its own.
pub(crate) fn with_token(record: &PairingRecord, token: &Token) -> PairingRecord {
    PairingRecord {
        spki: record.spki,
        token: duplicate(token),
        connector_name: record.connector_name.clone(),
    }
}

fn duplicate(token: &Token) -> Token {
    // invariant: a token's own hex form always reads back.
    #[allow(clippy::expect_used)]
    Token::from_hex(&token.to_hex()).expect("a token's hex form reads back")
}

/// Hands a successor token the login of `connection` got to `keep`, once.
pub(crate) fn keep_renewed(record: &PairingRecord, connection: &mut Connection, keep: Keep<'_>) {
    if let Some(next) = connection.renewed.take() {
        keep(&with_token(record, &next));
    }
}

/// A paired connection to `address` with `record`; a successor token goes to `keep` before the
/// connection is handed out.
///
/// # Errors
/// [`ClientError`] as [`open_paired_on`].
pub(crate) fn open_record(
    address: &str,
    default_port: u16,
    record: &PairingRecord,
    keep: Keep<'_>,
) -> Result<(Connection, Message), ClientError> {
    let (mut connection, status) = open_paired_on(
        address,
        default_port,
        record.spki,
        &record.token,
        CONNECT_TIMEOUT,
    )?;
    keep_renewed(record, &mut connection, keep);
    Ok((connection, status))
}

/// The keeper of `profile_id`'s record in the credential store. A failed write is told on
/// stderr; the old token then works on until its own 90 days.
pub(crate) fn keeper<'a>(
    app: &'a AppHandle,
    open: &'a OpenStore,
    profile_id: &'a str,
    address: &str,
) -> impl Fn(&PairingRecord) + 'a {
    // Picked now: after a Rotate the new key is not yet the one the name was picked by.
    let name = store_name(app, open, profile_id, address);
    move |record: &PairingRecord| {
        let stored = open.with_keychain(app, |store| store.set(&name, &record.to_bytes()));
        match stored {
            Ok(Ok(())) => {}
            Ok(Err(e)) => eprintln!("curvyo connector: the renewed token was not stored: {e}"),
            Err(problem) => {
                eprintln!("curvyo connector: the renewed token was not stored: {problem:?}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::time::Instant;

    use curvyo_connector_io::client::connect;
    use curvyo_connector_io::hub::{ControllerChoice, FakeSettings};
    use curvyo_connector_io::pin_verifier::PinMode;
    use curvyo_connector_io::server::{RunningServer, ServerConfig};

    use super::*;
    use crate::connector::record_name;

    fn rig() -> (RunningServer, tempfile::TempDir, PairingRecord) {
        let dir = tempfile::tempdir().unwrap();
        let server = RunningServer::start(&ServerConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 20,
                alarm_at_line: None,
            }),
            require_local_start: false,
            connector_name: "Test connector".to_owned(),
            issue_code: false,
        })
        .unwrap();
        let record = connect(
            &server.addr().to_string(),
            PinMode::Capture,
            CONNECT_TIMEOUT,
        )
        .unwrap()
        .pair(
            &server.current_code().unwrap(),
            "test app",
            Instant::now() + CONNECT_TIMEOUT,
        )
        .unwrap();
        (server, dir, record)
    }

    /// Every token of the connector in `dir` made `days` ago.
    fn age_tokens(dir: &std::path::Path, days: i64) {
        let path = dir.join("clients.json");
        let mut file: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let at = (time::OffsetDateTime::now_utc() - time::Duration::days(days))
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        for client in file["clients"].as_array_mut().unwrap() {
            client["issued"] = serde_json::Value::String(at.clone());
        }
        std::fs::write(&path, serde_json::to_string_pretty(&file).unwrap()).unwrap();
    }

    /// Criterion 80: a pairing of 46 days gets a successor at its next connection; the app keeps
    /// it in the store, the next connection uses it, and the old token stops working, so the
    /// pairing lives on past 90 days without pairing again.
    #[test]
    fn a_renewed_token_is_stored_and_used_by_the_next_connection() {
        let (server, dir, record) = rig();
        let address = server.addr().to_string();
        let store = tempfile::tempdir().unwrap();
        let store = curvyo_storage_io::CredentialStore::file(store.path(), "pass").unwrap();
        store.set(&record_name("p1"), &record.to_bytes()).unwrap();
        let load = || PairingRecord::from_bytes(&store.get(&record_name("p1")).unwrap().unwrap());
        let keep = |r: &PairingRecord| store.set(&record_name("p1"), &r.to_bytes()).unwrap();
        age_tokens(dir.path(), 46);

        let first = load().unwrap();
        let (_open, _) = open_record(&address, 0, &first, &keep).unwrap();
        let stored = load().unwrap();
        assert_ne!(
            stored.token.sha256_hex(),
            record.token.sha256_hex(),
            "the successor replaced the stored token"
        );
        assert_eq!(stored.spki, record.spki);
        assert_eq!(stored.connector_name, record.connector_name);

        // The next connection takes the stored successor and gets no other.
        let renewed_again = RefCell::new(false);
        let (_next, _) = open_record(&address, 0, &load().unwrap(), &|_| {
            *renewed_again.borrow_mut() = true;
        })
        .unwrap();
        assert!(
            !*renewed_again.borrow(),
            "a fresh token is not renewed again"
        );
        assert!(matches!(
            open_record(&address, 0, &record, &|_| {}),
            Err(ClientError::NoLongerPaired)
        ));
        // Past the old token's 90 days the stored one still logs in.
        age_tokens(dir.path(), 10);
        assert!(open_record(&address, 0, &load().unwrap(), &|_| {}).is_ok());
    }

    /// A young pairing is left as it is.
    #[test]
    fn a_young_token_is_not_touched() {
        let (server, _dir, record) = rig();
        let kept = RefCell::new(0);
        let keep = |_: &PairingRecord| *kept.borrow_mut() += 1;
        open_record(&server.addr().to_string(), 0, &record, &keep).unwrap();
        assert_eq!(*kept.borrow(), 0);
    }
}
