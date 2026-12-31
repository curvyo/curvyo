//! A session's side of pairing (addendum A6): the two SPAKE2 rounds, the refusals and the stored
//! client.

use std::time::Instant;

use curvyo_connector_core::{Message, admit, refusal};

use super::{MAX_NAME, PAIRING_IDLE, Pairing, Session, Socket, error, send, send_frame};
use crate::frames::{Frame, IoFrame, RefusalReason};
use crate::hex;
use crate::pairing_code::Refusal;
use crate::spake;
use crate::token::Token;
use curvyo_connector_core::ErrorCode;

impl Session {
    pub(super) fn pair_round_one(
        &mut self,
        socket: &mut Socket,
        name: &str,
        message: &str,
    ) -> bool {
        if name.is_empty() || name.chars().count() > MAX_NAME || name.chars().any(char::is_control)
        {
            return send(
                socket,
                error(ErrorCode::Malformed, "The client name is not valid."),
            );
        }
        let now = Instant::now();
        let password = match self.connector.begin_pair(now) {
            Ok(password) => password,
            Err(Refusal::Expired) => {
                return self.pair_refused(socket, RefusalReason::CodeExpired, 0);
            }
            Err(Refusal::NoCode) => return self.pair_refused(socket, RefusalReason::NoCode, 0),
        };
        let (exchange, reply) = spake::start_connector(&password, &self.connector.spki());
        let key = hex::decode(message).and_then(|m| exchange.finish(&m).ok());
        let Some(key) = key else {
            let left = self.connector.pair_failed();
            return self.pair_refused(socket, RefusalReason::WrongCode, left);
        };
        self.pairing = Some(Pairing {
            key,
            client_name: name.to_owned(),
            deadline: now + PAIRING_IDLE,
        });
        send_frame(
            socket,
            &Frame::Io(IoFrame::PairSpake {
                round: 1,
                client_name: None,
                message: hex::encode(&reply),
            }),
        )
    }

    pub(super) fn pair_round_two(&mut self, socket: &mut Socket, message: &str) -> bool {
        let Some(pairing) = self.pairing.take() else {
            return self.pair_refused(socket, RefusalReason::NoCode, 0);
        };
        let verified = hex::decode(message).is_some_and(|tag| pairing.key.verify_app_tag(&tag));
        if !verified {
            let left = self.connector.pair_failed();
            return self.pair_refused(socket, RefusalReason::WrongCode, left);
        }
        let Some(token) = Token::generate() else {
            self.connector.pair_failed();
            return self.pair_refused(socket, RefusalReason::NoCode, 0);
        };
        let Ok((name, role)) = self
            .connector
            .pair_succeeded(&pairing.client_name, &token.sha256_hex())
        else {
            return self.pair_refused(socket, RefusalReason::NoCode, 0);
        };
        let confirmation = Frame::Io(IoFrame::PairSpake {
            round: 2,
            client_name: None,
            message: hex::encode(&pairing.key.connector_tag()),
        });
        self.answered(Instant::now());
        send_frame(socket, &confirmation)
            && send(
                socket,
                Message::Paired {
                    token: token.to_hex().to_string(),
                },
            )
            && self.become_authenticated(socket, name, role, false)
            && self.send_machines(socket, Instant::now())
    }

    /// A refused pairing attempt: logged with the address and the reason (never the code),
    /// then the refusal frame.
    pub(super) fn pair_refused(
        &self,
        socket: &mut Socket,
        reason: RefusalReason,
        attempts_left: u8,
    ) -> bool {
        let word = match reason {
            RefusalReason::WrongCode => "wrong-code",
            RefusalReason::CodeExpired => "expired",
            RefusalReason::NoCode => "no-code",
        };
        self.connector.log_pair_failed(self.peer_ip, word);
        Self::refuse(socket, reason, attempts_left)
    }

    fn refuse(socket: &mut Socket, reason: RefusalReason, attempts_left: u8) -> bool {
        send_frame(
            socket,
            &Frame::Io(IoFrame::PairRefused {
                reason,
                attempts_left,
            }),
        )
    }

    pub(super) fn on_io(&mut self, socket: &mut Socket, frame: IoFrame) -> bool {
        match frame {
            IoFrame::PairSpake { .. }
                if admit(
                    self.connector.access_mode(Instant::now()),
                    self.peer.as_ref().map(|p| p.role),
                    &Message::Pair {
                        code: String::new(),
                        client_name: String::new(),
                    },
                )
                .is_err() =>
            {
                // A pairing frame is judged as `Pair` (addendum D4).
                send(socket, refusal(ErrorCode::Maintenance))
            }
            IoFrame::PairSpake {
                round: 1,
                client_name: Some(name),
                message,
            } if !self.follows() => self.pair_round_one(socket, &name, &message),
            IoFrame::PairSpake {
                round: 2, message, ..
            } => self.pair_round_two(socket, &message),
            IoFrame::PairSpake { .. } => send(
                socket,
                error(ErrorCode::Malformed, "This pairing frame does not fit."),
            ),
            IoFrame::PairRefused { .. } => send(
                socket,
                error(
                    ErrorCode::UnexpectedMessage,
                    "The connector does not accept this message.",
                ),
            ),
        }
    }
}
