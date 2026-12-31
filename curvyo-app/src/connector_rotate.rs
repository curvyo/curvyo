//! Rotate credentials from the Connectors section on the local network (`specs/yccg-cloud`
//! ux-notes 22.9, criterion 80): the connector's new key and this app's new token replace the
//! stored pairing; the answer names the apps that must pair again. The token stays in this
//! process and the credential store; the webview gets the fingerprint and the names.

use std::time::{Duration, Instant};

use curvyo_connector_core::Message;
use curvyo_connector_io::client::{ClientError, Connection};
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::spki::SpkiHash;
use curvyo_connector_io::token::Token;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::connector_dial::{Turn, with_route};
use crate::connector_link::LinkError;
use crate::connector_token::Keep;
use crate::device_keys::OpenStore;

/// How long the connector may take to rotate (the spec's bound, ux-notes 22.9).
const ROTATE_TIMEOUT: Duration = Duration::from_secs(60);

/// How a Rotate credentials ended.
#[derive(Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum RotateAnswer {
    /// The new key's fingerprint (`0064`'s form) and the apps whose pairing ended.
    Rotated {
        fingerprint: String,
        unpaired: Vec<String>,
    },
    /// The connector refused, in its fixed words without the closing full stop.
    Refused { cause: String },
    /// The connection failed.
    Failed { error: LinkError },
}

/// Rotates the connector of `opened`; the record with the new key and token goes
/// to `keep` before the answer is handed out, so the stored pairing never lags the connector.
pub(crate) fn rotate_record(
    opened: Result<Connection, ClientError>,
    keep: Keep<'_>,
) -> RotateAnswer {
    let mut connection = match opened {
        Ok(connection) => connection,
        Err(e) => return RotateAnswer::Failed { error: e.into() },
    };
    let answer = match connection.request(&Message::Rotate, Instant::now() + ROTATE_TIMEOUT) {
        Ok(answer) => answer,
        Err(e) => return RotateAnswer::Failed { error: e.into() },
    };
    match answer {
        Message::Rotated {
            token: Some(token),
            spki_sha256,
            unpaired,
            ..
        } => {
            let (Some(spki), Some(token)) = (
                SpkiHash::from_hex(&spki_sha256),
                Token::from_hex(token.expose()),
            ) else {
                return RotateAnswer::Failed {
                    error: LinkError::other(&"Rotated without a valid key or token"),
                };
            };
            keep(&PairingRecord {
                spki,
                token,
                connector_name: connection.greeting.name.clone(),
            });
            RotateAnswer::Rotated {
                fingerprint: spki.fingerprint(),
                unpaired: unpaired.into_iter().map(|client| client.name).collect(),
            }
        }
        Message::Error { message, .. } => RotateAnswer::Refused {
            cause: message.trim_end_matches('.').to_owned(),
        },
        other => RotateAnswer::Failed {
            error: LinkError::other(&format!("unexpected answer to Rotate: {other:?}")),
        },
    }
}

/// Rotate credentials of `profile_id`'s connector over a fresh connection on the local network.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_rotate(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
) -> RotateAnswer {
    with_route(
        &app,
        &open,
        (&profile_id, &address, None),
        |route, gates| rotate_record(route.log_in(gates, Turn::Wait), route.keep),
    )
    .unwrap_or_else(|error| RotateAnswer::Failed { error })
}

#[cfg(test)]
#[path = "connector_rotate_tests.rs"]
mod tests;
