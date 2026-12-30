//! The Read from machine call to a profile's connector (`specs/0174` J16): one `ReadSettings`
//! over a fresh paired connection and its answer in the words the webview takes.

use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ControllerSettings, ErrorCode, Message, RowNote, SettingLock, SettingResult, SettingWrite,
    SettingsSource, SettingsTable, WriteReason,
    ini::{FileHash, SettingsFile},
};
use curvyo_connector_io::client::{ClientError, Connection, DEFAULT_PORT};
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
    /// The controller's settings, and every `$` row it printed (empty from an older connector).
    Read {
        settings: Box<ControllerSettings>,
        table: SettingsTable,
        /// The settings locked at the connector (ADR xw54); empty from an older connector.
        locks: Vec<SettingLock>,
        /// Where the table is from (`grbl`, `linuxcnc_ini`, `smoothie_config`, `duet_config_g`).
        source: SettingsSource,
        /// The INI file of a file source, as read.
        file: Option<SettingsFile>,
        /// Why a file source has no rows.
        cause: Option<String>,
        /// A line of detail under a row of a file source (a Duet parameter another file sets).
        notes: Vec<RowNote>,
    },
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
        Message::SettingsRead {
            settings,
            table,
            locks,
            source,
            file,
            cause,
            notes,
        } => ReadAnswer::Read {
            settings: Box::new(settings),
            table,
            locks,
            source,
            file,
            cause,
            notes,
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

/// What a press of Write came to (ADR fv64).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum WriteAnswer {
    /// One result per row and the table the controller printed after the writes.
    Written {
        results: Vec<SettingResult>,
        table: SettingsTable,
        /// A file source: the file as it is now.
        file: Option<SettingsFile>,
    },
    /// No write is possible, and that is no error.
    NotAvailable { why: Unavailable },
    /// The connector refused: a state that moves.
    Refused { message: String },
    /// Only an owner changes machine settings.
    OwnerRequired { message: String },
    /// The write failed, or the link did.
    Failed { message: String },
}

/// The answer the connector's reply to a `WriteSettings` stands for; `None` for a message that is
/// no reply.
pub(crate) fn write_answer_of(message: Message) -> Option<WriteAnswer> {
    Some(match message {
        Message::SettingsWritten {
            results,
            table,
            file,
        } => WriteAnswer::Written {
            results,
            table,
            file,
        },
        Message::Error { code, message } => match code {
            ErrorCode::WrongState => WriteAnswer::Refused { message },
            ErrorCode::OwnerRequired => WriteAnswer::OwnerRequired { message },
            ErrorCode::NotAvailable => WriteAnswer::NotAvailable {
                why: Unavailable::Kind,
            },
            ErrorCode::UnknownType => WriteAnswer::NotAvailable {
                why: Unavailable::OldConnector,
            },
            ErrorCode::Maintenance | ErrorCode::MaintenanceClosed => WriteAnswer::NotAvailable {
                why: Unavailable::Maintenance,
            },
            _ => WriteAnswer::Failed { message },
        },
        _ => return None,
    })
}

fn write_failed(error: ClientError) -> WriteAnswer {
    WriteAnswer::Failed {
        message: format!("{:?}", LinkError::from(error)),
    }
}

/// Writes the rows to the controller behind `address` for the profile `profile_id`.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_write_settings(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    rows: Vec<SettingWrite>,
    reason: Option<WriteReason>,
    file_base: Option<FileHash>,
) -> WriteAnswer {
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => {
            return WriteAnswer::Failed {
                message: format!("{error:?}"),
            };
        }
    };
    let mut connection = match crate::connector_token::open_record(
        &address,
        DEFAULT_PORT,
        &record,
        &crate::connector_token::keeper(&app, &open, &profile_id, &address),
    ) {
        Ok((connection, _)) => connection,
        Err(e) => return write_failed(e),
    };
    if let Err(e) = connection.send(&Message::WriteSettings {
        rows,
        reason,
        file_base,
    }) {
        return write_failed(e);
    }
    let deadline = Instant::now() + ANSWER_LIMIT;
    loop {
        match connection.recv_message(deadline) {
            Ok(message) => {
                if let Some(answer) = write_answer_of(message) {
                    return answer;
                }
            }
            Err(e) => return write_failed(e),
        }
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
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => {
            return ReadAnswer::Failed {
                message: format!("{error:?}"),
            };
        }
    };
    match crate::connector_token::open_record(
        &address,
        DEFAULT_PORT,
        &record,
        &crate::connector_token::keeper(&app, &open, &profile_id, &address),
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

    /// S1-C13 on the app's side: an owner's refusal and a state refusal have their own words.
    #[test]
    fn every_write_reply_maps_to_one_answer() {
        assert!(matches!(
            write_answer_of(error(ErrorCode::OwnerRequired)),
            Some(WriteAnswer::OwnerRequired { .. })
        ));
        assert!(matches!(
            write_answer_of(error(ErrorCode::WrongState)),
            Some(WriteAnswer::Refused { .. })
        ));
        assert!(matches!(
            write_answer_of(error(ErrorCode::UnknownType)),
            Some(WriteAnswer::NotAvailable {
                why: Unavailable::OldConnector
            })
        ));
        assert!(write_answer_of(Message::GetStatus).is_none());
    }
}
