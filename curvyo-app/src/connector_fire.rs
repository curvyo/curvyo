//! The Power step's fire press over a profile's connector (`specs/3q0n` slice 12, ADR p4a3
//! decision 10): one `FireTest` over a fresh paired connection that stays open until the
//! connector says `FireEnded`. Closing it, by the app going away, makes the connector stop the
//! step and write `M5` itself.

use std::time::{Duration, Instant};

use curvyo_connector_core::{ErrorCode, FireOutcome, Message};
use curvyo_connector_io::client::DEFAULT_PORT;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::connector::load_record;
use crate::device_keys::OpenStore;

/// The most a step may take: the longest dwell, the connector's grace and the wait for a stop.
const ANSWER_LIMIT: Duration = Duration::from_secs(10);

/// What a fire press came to, in the words the Power step takes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FireAnswer {
    /// The connector said how the step ended.
    Ended { outcome: FireOutcome },
    /// An older connector does not know `FireTest`.
    Unsupported,
    /// The connector refused or the link failed.
    Error { message: String },
}

/// The answer a message of the connector is, `None` for the statuses in between.
pub(crate) fn answer_of(message: Message) -> Option<FireAnswer> {
    match message {
        Message::FireEnded { outcome } => Some(FireAnswer::Ended { outcome }),
        Message::Error {
            code: ErrorCode::UnknownType,
            ..
        } => Some(FireAnswer::Unsupported),
        Message::Error {
            code: ErrorCode::OwnerRequired,
            ..
        } => Some(FireAnswer::Error {
            message: "Only an owner fires".to_owned(),
        }),
        Message::Error { message, .. } => Some(FireAnswer::Error { message }),
        _ => None,
    }
}

/// Fires one step of the power test: `s` and `dwell_ms` as the session's order gave them.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn connector_fire_test(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    s: u32,
    dwell_ms: u32,
) -> FireAnswer {
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => {
            return FireAnswer::Error {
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
        Err(e) => {
            return FireAnswer::Error {
                message: e.to_string(),
            };
        }
    };
    if let Err(e) = connection.send(&Message::FireTest { s, dwell_ms }) {
        return FireAnswer::Error {
            message: e.to_string(),
        };
    }
    let deadline = Instant::now() + ANSWER_LIMIT;
    loop {
        match connection.recv_message(deadline) {
            Ok(message) => {
                if let Some(answer) = answer_of(message) {
                    return answer;
                }
            }
            // The link ended while the step ran: the connector stops it on its own.
            Err(_) => {
                return FireAnswer::Ended {
                    outcome: FireOutcome::Lost,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reply_maps_to_one_answer() {
        assert_eq!(
            answer_of(Message::FireEnded {
                outcome: FireOutcome::Done
            }),
            Some(FireAnswer::Ended {
                outcome: FireOutcome::Done
            })
        );
        let error = |code| Message::Error {
            code,
            message: "text".to_owned(),
        };
        assert_eq!(
            answer_of(error(ErrorCode::UnknownType)),
            Some(FireAnswer::Unsupported)
        );
        assert_eq!(
            answer_of(error(ErrorCode::OwnerRequired)),
            Some(FireAnswer::Error {
                message: "Only an owner fires".to_owned()
            })
        );
        assert_eq!(
            answer_of(error(ErrorCode::WrongState)),
            Some(FireAnswer::Error {
                message: "text".to_owned()
            })
        );
        assert_eq!(answer_of(Message::GetStatus), None);
    }
}
