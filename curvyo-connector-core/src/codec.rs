//! Converts between messages and frames (one JSON text each), with typed errors.

use serde::Deserialize;
use serde::de::IntoDeserializer as _;

use crate::machine_id::MachineId;
use crate::message::{ErrorCode, Message, MessageKind};
use crate::scope::{Scope, scope};

/// The largest frame, in bytes (ADR 0035 §5).
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;

/// Why a frame could not be decoded or a message not encoded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CodecError {
    /// The frame is longer than [`MAX_FRAME_BYTES`]; it was not parsed.
    #[error("frame of {len} bytes is above the limit of {MAX_FRAME_BYTES}")]
    FrameTooLarge {
        /// The frame's length in bytes.
        len: usize,
    },
    /// Not JSON, or a known type with a missing or wrongly typed field.
    #[error("malformed message: {0}")]
    Malformed(String),
    /// A JSON object whose `type` this version does not know.
    #[error("unknown message type {0:?}")]
    UnknownType(String),
    /// The message cannot be written as JSON.
    #[error("cannot encode message: {0}")]
    Encode(String),
}

impl CodecError {
    /// The `Error` message the connector sends back; the connection stays open.
    #[must_use]
    pub fn to_error_message(&self) -> Message {
        let (code, message) = match self {
            CodecError::FrameTooLarge { .. } => {
                (ErrorCode::FrameTooLarge, "A frame is at most 1 MiB.")
            }
            CodecError::UnknownType(_) => (ErrorCode::UnknownType, "Unknown message type."),
            CodecError::Malformed(_) | CodecError::Encode(_) => (
                ErrorCode::Malformed,
                "The message is not valid JSON or has a missing or wrongly typed field.",
            ),
        };
        Message::Error {
            code,
            message: message.to_owned(),
        }
    }
}

/// A message and the machine it is about (ADR r7rs): what one frame holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Envelope {
    /// The machine; none for a message of the connector, or for a request that leaves the
    /// connector its only one.
    pub machine: Option<MachineId>,
    /// The message.
    pub message: Message,
}

impl From<Message> for Envelope {
    fn from(message: Message) -> Self {
        Self {
            machine: None,
            message,
        }
    }
}

#[derive(Deserialize)]
struct Peek {
    #[serde(default)]
    machine: Option<MachineId>,
}

/// Writes a message that names no machine as one JSON text.
///
/// # Errors
/// [`CodecError::Encode`] when a number is not finite.
pub fn encode(message: &Message) -> Result<String, CodecError> {
    serde_json::to_string(message).map_err(|e| CodecError::Encode(e.to_string()))
}

/// Writes one frame: `type`, then `machine` when there is one, then the message's fields.
///
/// # Errors
/// As [`encode`].
pub fn encode_envelope(envelope: &Envelope) -> Result<String, CodecError> {
    let mut text = encode(&envelope.message)?;
    if let Some(machine) = envelope.machine {
        // invariant: an internally tagged message is written as `{"type":"<Kind>"` first, and no
        // kind's name holds a quote.
        let at = text
            .match_indices('"')
            .nth(3)
            .map_or(text.len(), |(quote, _)| quote + 1);
        text.insert_str(at, &format!(r#","machine":"{machine}""#));
    }
    Ok(text)
}

/// Reads one frame that names no machine. A frame that names one is refused, so that no caller
/// loses the id without noticing: it reads [`decode_envelope`].
///
/// # Errors
/// As [`decode_envelope`].
pub fn decode(frame: &str) -> Result<Message, CodecError> {
    let envelope = decode_envelope(frame)?;
    match envelope.machine {
        None => Ok(envelope.message),
        Some(_) => Err(CodecError::Malformed(
            "the frame names a machine".to_owned(),
        )),
    }
}

/// Reads one frame.
///
/// # Errors
/// [`CodecError::FrameTooLarge`] before any parsing, then [`CodecError::Malformed`] (also for a
/// message of the connector that names a machine) or [`CodecError::UnknownType`].
pub fn decode_envelope(frame: &str) -> Result<Envelope, CodecError> {
    if frame.len() > MAX_FRAME_BYTES {
        return Err(CodecError::FrameTooLarge { len: frame.len() });
    }
    let message = serde_json::from_str::<Message>(frame).map_err(|e| classify(frame, &e))?;
    let machine = serde_json::from_str::<Peek>(frame)
        .map_err(|e| CodecError::Malformed(e.to_string()))?
        .machine;
    if machine.is_some() && scope(&message) == Scope::Connector {
        return Err(CodecError::Malformed(
            "a message of the connector names a machine".to_owned(),
        ));
    }
    Ok(Envelope { machine, message })
}

fn classify(frame: &str, error: &serde_json::Error) -> CodecError {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(frame) else {
        return CodecError::Malformed(error.to_string());
    };
    let known = |name: &str| {
        let name: serde::de::value::StrDeserializer<'_, serde::de::value::Error> =
            name.into_deserializer();
        MessageKind::deserialize(name).is_ok()
    };
    match value.get("type").and_then(serde_json::Value::as_str) {
        Some(name) if !known(name) => CodecError::UnknownType(name.to_owned()),
        _ => CodecError::Malformed(error.to_string()),
    }
}
