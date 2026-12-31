//! What a session writes: a frame under the machine it is about, and the answers that are errors.

use curvyo_connector_core::{ErrorCode, MachineId, Message, Scope, scope};

use super::Socket;
use crate::frames::{self, Frame};

/// The machine `message` names: its machine for an event, the request's for an `Error`.
pub(crate) fn named_by(
    message: &Message,
    machine: Option<MachineId>,
    request: Option<MachineId>,
) -> Option<MachineId> {
    match scope(message) {
        Scope::Machine => machine,
        Scope::Connector => None,
        Scope::Answer => request,
    }
}

pub(super) fn send_frame(socket: &mut Socket, frame: &Frame) -> bool {
    let machine = match frame {
        Frame::Core(message) => named_by(message, socket.machine, socket.request),
        Frame::Io(_) => None,
    };
    match frames::encode_named(frame, machine) {
        Ok(text) => socket.send(tungstenite::Message::text(text)).is_ok(),
        Err(_) => false,
    }
}

pub(super) fn send(socket: &mut Socket, message: Message) -> bool {
    send_frame(socket, &Frame::Core(message))
}

pub(super) fn error(code: ErrorCode, text: &str) -> Message {
    Message::Error {
        code,
        message: text.to_owned(),
    }
}

pub(super) fn not_accepted() -> Message {
    error(
        ErrorCode::UnexpectedMessage,
        "The connector does not accept this message.",
    )
}
