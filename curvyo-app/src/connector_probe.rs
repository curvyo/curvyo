//! One probing leg of the Jog tab's Probe section over a profile's connector (`specs/3q0n` slice
//! 16, ADR 658s): one `Probe` over a fresh paired connection that stays open until the connector
//! says `Probed`. Closing it, by the app going away, makes the connector stop the leg itself.

use std::time::{Duration, Instant};

use curvyo_connector_core::{ErrorCode, Feed, JogAxis, Message, Millimetres, ProbeSign};
use curvyo_connector_io::client::DEFAULT_PORT;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::connector::load_record;
use crate::device_keys::OpenStore;

/// The most a leg may take: the longest travel at the slowest feed would be longer, so the
/// connector's own clock ends it; this only bounds the app's wait.
const ANSWER_LIMIT: Duration = Duration::from_secs(600);

/// What a probing leg came to, in the words the Probe section takes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ProbeAnswer {
    /// The probe touched at this machine position.
    Contact { at: [f64; 3] },
    /// The leg ended without a contact, with the controller's words.
    Ended { cause: String, text: String },
    /// An older connector does not know `Probe`.
    Unsupported,
    /// The connector refused or the link failed; nothing was written.
    Error { code: String, message: String },
}

/// The answer a message of the connector is, `None` for the statuses in between.
pub(crate) fn answer_of(message: Message) -> Option<ProbeAnswer> {
    match message {
        Message::Probed {
            contact: Some(at), ..
        } => Some(ProbeAnswer::Contact {
            at: at.map(|v| v.0),
        }),
        Message::Probed { text, .. } => Some(ProbeAnswer::Ended {
            cause: "no_contact".to_owned(),
            text: text.unwrap_or_default(),
        }),
        Message::Error {
            code: ErrorCode::UnknownType,
            ..
        } => Some(ProbeAnswer::Unsupported),
        Message::Error { code, message } => Some(ProbeAnswer::Error {
            code: format!("{code:?}"),
            message: match code {
                ErrorCode::OwnerRequired => "Only an owner probes".to_owned(),
                _ => message,
            },
        }),
        _ => None,
    }
}

/// Runs one probing leg as the session's `send` gave it.
#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)]
pub(crate) fn connector_probe(
    app: AppHandle,
    open: State<'_, OpenStore>,
    profile_id: String,
    address: String,
    axis: String,
    direction: String,
    max_travel: f64,
    feed: f64,
) -> ProbeAnswer {
    let failed = |message: String| ProbeAnswer::Error {
        code: "Link".to_owned(),
        message,
    };
    let axis = match axis.as_str() {
        "X" => JogAxis::X,
        "Y" => JogAxis::Y,
        "Z" => JogAxis::Z,
        _ => return failed("Not an axis".to_owned()),
    };
    let direction = match direction.as_str() {
        "plus" => ProbeSign::Plus,
        "minus" => ProbeSign::Minus,
        _ => return failed("Not a direction".to_owned()),
    };
    let record = match load_record(&app, &open, &profile_id, &address) {
        Ok(record) => record,
        Err(error) => return failed(format!("{error:?}")),
    };
    let mut connection = match crate::connector_token::open_record(
        &address,
        DEFAULT_PORT,
        &record,
        &crate::connector_token::keeper(&app, &open, &profile_id, &address),
    ) {
        Ok((connection, _)) => connection,
        Err(e) => return failed(e.to_string()),
    };
    let leg = Message::Probe {
        axis,
        direction,
        max_travel: Millimetres(max_travel),
        feed: Feed(feed),
    };
    if let Err(e) = connection.send(&leg) {
        return failed(e.to_string());
    }
    let deadline = Instant::now() + ANSWER_LIMIT;
    loop {
        match connection.recv_message(deadline) {
            Ok(message) => {
                if let Some(answer) = answer_of(message) {
                    return answer;
                }
            }
            // The link ended while the leg ran: the connector stops it on its own.
            Err(_) => {
                return ProbeAnswer::Ended {
                    cause: "lost".to_owned(),
                    text: String::new(),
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
        let at = [Millimetres(1.0), Millimetres(2.0), Millimetres(-3.0)];
        assert_eq!(
            answer_of(Message::Probed {
                contact: Some(at),
                text: None
            }),
            Some(ProbeAnswer::Contact {
                at: [1.0, 2.0, -3.0]
            })
        );
        assert_eq!(
            answer_of(Message::Probed {
                contact: None,
                text: Some("Probe fail (alarm 5)".to_owned())
            }),
            Some(ProbeAnswer::Ended {
                cause: "no_contact".to_owned(),
                text: "Probe fail (alarm 5)".to_owned()
            })
        );
        let error = |code| Message::Error {
            code,
            message: "text".to_owned(),
        };
        assert_eq!(
            answer_of(error(ErrorCode::UnknownType)),
            Some(ProbeAnswer::Unsupported)
        );
        assert_eq!(
            answer_of(error(ErrorCode::ProbeClosed)),
            Some(ProbeAnswer::Error {
                code: "ProbeClosed".to_owned(),
                message: "text".to_owned()
            })
        );
        assert_eq!(answer_of(Message::GetStatus), None);
    }
}
