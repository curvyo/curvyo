//! The Read from machine call to a profile's connector (`specs/0174` J16): one `ReadSettings`
//! over a fresh paired connection and its answer in the words the webview takes.

use std::time::{Duration, Instant};

use curvyo_connector_core::{ControllerSettings, ErrorCode, Message};
use curvyo_connector_io::client::{
    CONNECT_TIMEOUT, ClientError, Connection, DEFAULT_PORT, open_paired_on,
};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::connector::load_record;
use crate::connector_link::LinkError;
use crate::device_keys::OpenStore;

/// How long the app waits for the answer; the connector's own limit for the `$$` is 5 s.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

/// Why a read is not available.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Unavailable {
    /// HPGL, GP-GL, the fake controller.
    Kind,
    /// The connector is older than the app and does not know `ReadSettings`.
    OldConnector,
    /// The connector is in maintenance mode.
    Maintenance,
}

/// What a press of Read from machine came to.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ReadAnswer {
    /// The controller's settings.
    Read { settings: Box<ControllerSettings> },
    /// No read is possible, and that is no error.
    NotAvailable { why: Unavailable },
    /// The connector refused: a job or a motion is on.
    Refused { message: String },
    /// The read failed, or the link did.
    Failed { message: String },
}

/// The answer the connector's reply stands for; `None` for a message that is no reply.
pub(crate) fn answer_of(message: Message) -> Option<ReadAnswer> {
    Some(match message {
        Message::SettingsRead { settings } => ReadAnswer::Read {
            settings: Box::new(settings),
        },
        Message::Error { code, message } => match code {
            ErrorCode::WrongState => ReadAnswer::Refused { message },
            ErrorCode::NotAvailable => ReadAnswer::NotAvailable {
                why: Unavailable::Kind,
            },
            // An older connector keeps the connection and says it does not know the type.
            ErrorCode::UnknownType => ReadAnswer::NotAvailable {
                why: Unavailable::OldConnector,
            },
            ErrorCode::Maintenance | ErrorCode::MaintenanceClosed => ReadAnswer::NotAvailable {
                why: Unavailable::Maintenance,
            },
            _ => ReadAnswer::Failed { message },
        },
        _ => return None,
    })
}

fn failed(error: ClientError) -> ReadAnswer {
    ReadAnswer::Failed {
        message: format!("{:?}", LinkError::from(error)),
    }
}

fn ask(connection: &mut Connection) -> ReadAnswer {
    if let Err(e) = connection.send(&Message::ReadSettings) {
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

/// Reads the settings of the controller behind `address` for the profile `profile_id`.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_read_settings(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
) -> ReadAnswer {
    let record = match load_record(&app, &open, &profile_id) {
        Ok(record) => record,
        Err(error) => {
            return ReadAnswer::Failed {
                message: format!("{error:?}"),
            };
        }
    };
    match open_paired_on(
        &address,
        DEFAULT_PORT,
        record.spki,
        &record.token,
        CONNECT_TIMEOUT,
    ) {
        Ok((mut connection, _)) => ask(&mut connection),
        Err(e) => failed(e),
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

    /// The mapping table: each code of the connector's answer has its own word.
    #[test]
    fn every_reply_maps_to_one_answer() {
        let why = |code| match answer_of(error(code)) {
            Some(ReadAnswer::NotAvailable { why }) => Some(why),
            _ => None,
        };
        assert_eq!(why(ErrorCode::NotAvailable), Some(Unavailable::Kind));
        assert_eq!(why(ErrorCode::UnknownType), Some(Unavailable::OldConnector));
        assert_eq!(why(ErrorCode::Maintenance), Some(Unavailable::Maintenance));
        assert!(matches!(
            answer_of(error(ErrorCode::WrongState)),
            Some(ReadAnswer::Refused { .. })
        ));
        assert!(matches!(
            answer_of(error(ErrorCode::NotRead)),
            Some(ReadAnswer::Failed { .. })
        ));
        assert!(
            answer_of(Message::GetStatus).is_none(),
            "a status is no reply"
        );
    }
}
