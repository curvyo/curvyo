//! The frames of this crate beside core's messages: the two `PairSpake` frames each way and
//! `PairRefused` (ADR 0035 §6, addendum A6), and the dispatch of one text frame.

use curvyo_connector_core::{CodecError, Envelope, MAX_FRAME_BYTES, MachineId, Message};
use serde::{Deserialize, Serialize};

/// The path the WebSocket is served on; any other path gets HTTP 404.
pub const PATH: &str = "/connector";

/// The size limit of the WebSocket itself: twice the frame limit of the protocol, so a frame
/// between 1 and 2 MiB gets an `Error` and the connection stays open (P5), and a far larger one
/// ends the connection.
pub const SOCKET_LIMIT: usize = 2 * MAX_FRAME_BYTES;

/// Why a pairing attempt got no `Paired`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefusalReason {
    /// The confirmation did not verify: a wrong code, or another key in between.
    WrongCode,
    /// The code is older than 10 minutes.
    CodeExpired,
    /// There is no valid code, it is spent, or another exchange is running.
    NoCode,
}

/// A frame only `-io` knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum IoFrame {
    /// One SPAKE2 step: round 1 carries the public message (and the app's name), round 2 the
    /// confirmation.
    PairSpake {
        /// 1 or 2.
        round: u8,
        /// The app's name, in the app's round 1 only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        client_name: Option<String>,
        /// Lower-case hex.
        message: String,
    },
    /// The connector ends the exchange.
    PairRefused {
        /// Why.
        reason: RefusalReason,
        /// Attempts the code still allows.
        attempts_left: u8,
    },
}

/// What one text frame holds.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // one value per frame, never stored in bulk
pub enum Frame {
    /// A message of core's protocol.
    Core(Message),
    /// A frame of this crate.
    Io(IoFrame),
}

#[derive(Deserialize)]
struct Peek<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    #[serde(default)]
    machine: Option<serde::de::IgnoredAny>,
}

/// A frame and the machine it names (ADR r7rs).
#[derive(Debug, Clone, PartialEq)]
pub struct Named {
    /// The machine of the envelope; never one for a frame of this crate.
    pub machine: Option<MachineId>,
    /// The frame.
    pub frame: Frame,
}

/// Reads one text frame: the size check first, then `PairSpake` and `PairRefused` as `-io`
/// frames, everything else through core's decoder.
///
/// # Errors
/// As [`curvyo_connector_core::decode_envelope`].
pub fn decode_named(text: &str) -> Result<Named, CodecError> {
    if text.len() > MAX_FRAME_BYTES {
        return Err(CodecError::FrameTooLarge { len: text.len() });
    }
    let peek = serde_json::from_str::<Peek>(text).ok();
    let io = peek
        .as_ref()
        .is_some_and(|p| p.kind == "PairSpake" || p.kind == "PairRefused");
    if io {
        if peek.is_some_and(|p| p.machine.is_some()) {
            return Err(CodecError::Malformed(
                "a pairing frame names a machine".to_owned(),
            ));
        }
        return serde_json::from_str(text)
            .map(|frame| Named {
                machine: None,
                frame: Frame::Io(frame),
            })
            .map_err(|e| CodecError::Malformed(e.to_string()));
    }
    curvyo_connector_core::decode_envelope(text).map(|envelope| Named {
        machine: envelope.machine,
        frame: Frame::Core(envelope.message),
    })
}

/// [`decode_named`] for a frame that names no machine; one that does is refused, so that no
/// caller drops the id without noticing.
///
/// # Errors
/// As [`decode_named`].
pub fn decode(text: &str) -> Result<Frame, CodecError> {
    let named = decode_named(text)?;
    match named.machine {
        None => Ok(named.frame),
        Some(_) => Err(CodecError::Malformed(
            "the frame names a machine".to_owned(),
        )),
    }
}

/// Writes one frame that names `machine`.
///
/// # Errors
/// [`CodecError::Encode`].
pub fn encode_named(frame: &Frame, machine: Option<MachineId>) -> Result<String, CodecError> {
    match frame {
        Frame::Core(message) => curvyo_connector_core::encode_envelope(&Envelope {
            machine,
            message: message.clone(),
        }),
        Frame::Io(io) => serde_json::to_string(io).map_err(|e| CodecError::Encode(e.to_string())),
    }
}

/// Writes one frame that names no machine.
///
/// # Errors
/// [`CodecError::Encode`].
pub fn encode(frame: &Frame) -> Result<String, CodecError> {
    encode_named(frame, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_sends_each_type_to_its_decoder() {
        let spake = r#"{"type":"PairSpake","round":2,"message":"ab"}"#;
        assert!(matches!(
            decode(spake),
            Ok(Frame::Io(IoFrame::PairSpake { round: 2, .. }))
        ));
        assert!(matches!(
            decode(r#"{"type":"GetStatus"}"#),
            Ok(Frame::Core(Message::GetStatus))
        ));
        assert!(matches!(
            decode(r#"{"type":"PairSpake","round":"x"}"#),
            Err(CodecError::Malformed(_))
        ));
        assert!(matches!(
            decode(r#"{"type":"Nope"}"#),
            Err(CodecError::UnknownType(_))
        ));
        assert!(matches!(decode("not json"), Err(CodecError::Malformed(_))));
    }

    #[test]
    fn the_size_limit_is_checked_first() {
        let big = format!(
            r#"{{"type":"PairSpake","round":1,"message":"{}"}}"#,
            "a".repeat(MAX_FRAME_BYTES)
        );
        assert!(matches!(
            decode(&big),
            Err(CodecError::FrameTooLarge { .. })
        ));
    }
}
