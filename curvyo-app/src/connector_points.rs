//! The Jog tab's points over a profile's connector (`specs/3q0n` slice 4c): `ReadPoints` and
//! `SetPoint` over a fresh paired connection with the answer in the words the webview takes, and
//! Go to as a path held on the profile's hold connection like a held jog (keep-alive and release
//! are the jog's own commands).

use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ErrorCode, Leg, Message, PointKey, PointSet, PointsTable, SettingLock, WriteOutcome,
};
use curvyo_connector_io::client::{ClientError, DEFAULT_PORT};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::connector::{ConnectorState, job_state, load_record};
use crate::connector_link::{CommandAnswer, LinkError};
use crate::connector_settings::Unavailable;
use crate::device_keys::OpenStore;

/// How long the app waits for the answer; the connector's own limit for a read is 5 s.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

/// What the webview asks of the points.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum PointsRequest {
    /// `ReadPoints`.
    Read,
    /// `SetPoint`.
    Set { key: PointKey, how: PointSet },
}

/// What a read or a write of the points came to.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum PointsAnswer {
    /// The points as `$#` and `$G` printed them, and the locks at the connector.
    Read {
        points: PointsTable,
        locks: Vec<SettingLock>,
    },
    /// A write's outcome and the points read after it.
    Written {
        outcome: WriteOutcome,
        points: PointsTable,
    },
    /// No points are possible, and that is no error.
    NotAvailable { why: Unavailable },
    /// The connector refused: a job or a motion is on, or homing is needed.
    Refused { message: String },
    /// Only an owner reads and writes the points.
    OwnerRequired { message: String },
    /// The operation failed, or the link did.
    Failed { message: String },
}

/// The answer the connector's reply stands for; `None` for a message that is no reply.
pub(crate) fn answer_of(message: Message) -> Option<PointsAnswer> {
    Some(match message {
        Message::PointsRead { points, locks } => PointsAnswer::Read { points, locks },
        Message::PointsWritten { outcome, points } => PointsAnswer::Written { outcome, points },
        Message::Error { code, message } => match code {
            ErrorCode::WrongState | ErrorCode::HomeRequired => PointsAnswer::Refused { message },
            ErrorCode::OwnerRequired => PointsAnswer::OwnerRequired { message },
            ErrorCode::NotAvailable => PointsAnswer::NotAvailable {
                why: Unavailable::Kind,
            },
            ErrorCode::UnknownType => PointsAnswer::NotAvailable {
                why: Unavailable::OldConnector,
            },
            ErrorCode::Maintenance | ErrorCode::MaintenanceClosed => PointsAnswer::NotAvailable {
                why: Unavailable::Maintenance,
            },
            _ => PointsAnswer::Failed { message },
        },
        _ => return None,
    })
}

fn failed(error: ClientError) -> PointsAnswer {
    PointsAnswer::Failed {
        message: format!("{:?}", LinkError::from(error)),
    }
}

/// Reads or writes the points of the controller behind `address` for the profile `profile_id`.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_points(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    request: PointsRequest,
) -> PointsAnswer {
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => {
            return PointsAnswer::Failed {
                message: format!("{error:?}"),
            };
        }
    };
    let (mut connection, _) = match crate::connector_token::open_record(
        &address,
        DEFAULT_PORT,
        &record,
        &crate::connector_token::keeper(&app, &open, &profile_id, &address),
    ) {
        Ok(opened) => opened,
        Err(e) => return failed(e),
    };
    let message = match request {
        PointsRequest::Read => Message::ReadPoints,
        PointsRequest::Set { key, how } => Message::SetPoint { key, how },
    };
    if let Err(e) = connection.send(&message) {
        return failed(e);
    }
    let deadline = Instant::now() + ANSWER_LIMIT;
    loop {
        match connection.recv_message(deadline) {
            Ok(message) => {
                if let Some(answer) = answer_of(message) {
                    return answer;
                }
            }
            Err(e) => return failed(e),
        }
    }
}

/// Go to or Lower Z: the legs the session computed as one path held on the profile's hold
/// connection; the webview keeps it alive with `connector_jog_keep` and ends it with
/// `connector_jog_release`.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_path_hold(
    app: AppHandle,
    open: State<'_, OpenStore>,
    connector: State<'_, ConnectorState>,
    profile_id: String,
    address: String,
    legs: Vec<Leg>,
) -> CommandAnswer {
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => return CommandAnswer::Failed { error },
    };
    match crate::connector_token::open_record(
        &address,
        DEFAULT_PORT,
        &record,
        &crate::connector_token::keeper(&app, &open, &profile_id, &address),
    ) {
        Ok((connection, status)) => connector.holds.start_message(
            &profile_id,
            connection,
            job_state(&status),
            &Message::MovePath { legs },
        ),
        Err(e) => CommandAnswer::Failed { error: e.into() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(code: ErrorCode) -> Message {
        Message::Error {
            code,
            message: "text".to_owned(),
        }
    }

    /// The mapping table: each reply of the connector has its own word.
    #[test]
    fn every_reply_maps_to_one_answer() {
        assert!(matches!(
            answer_of(Message::PointsRead {
                points: PointsTable::default(),
                locks: Vec::new()
            }),
            Some(PointsAnswer::Read { .. })
        ));
        assert!(matches!(
            answer_of(Message::PointsWritten {
                outcome: WriteOutcome::Locked,
                points: PointsTable::default()
            }),
            Some(PointsAnswer::Written {
                outcome: WriteOutcome::Locked,
                ..
            })
        ));
        for (code, ok) in [
            (ErrorCode::WrongState, "refused"),
            (ErrorCode::HomeRequired, "refused"),
            (ErrorCode::OwnerRequired, "owner"),
            (ErrorCode::UnknownType, "old"),
            (ErrorCode::NotRead, "failed"),
        ] {
            let word = match answer_of(error(code)) {
                Some(PointsAnswer::Refused { .. }) => "refused",
                Some(PointsAnswer::OwnerRequired { .. }) => "owner",
                Some(PointsAnswer::NotAvailable {
                    why: Unavailable::OldConnector,
                }) => "old",
                Some(PointsAnswer::Failed { .. }) => "failed",
                other => panic!("{other:?}"),
            };
            assert_eq!(word, ok, "{code:?}");
        }
        assert!(answer_of(Message::GetStatus).is_none());
    }
}
