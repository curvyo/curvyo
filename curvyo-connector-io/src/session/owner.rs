//! A session's setup and owner calls (A6, A9 to A11, A16, A18, A19): the access gate has let them
//! through; this sends each to the hub and answers.

use std::time::Instant;

use curvyo_connector_core::{ConnectorConfig, Message, Peer, Role, Secret};

use super::{Session, Socket, send};
use crate::connector::ExitReason;

impl Session {
    /// `ApplyConfig`: in maintenance mode the sender becomes the owner, and this connection goes
    /// on as an owner's session without a new login (addendum D6).
    pub(super) fn on_apply(
        &mut self,
        socket: &mut Socket,
        config: ConnectorConfig,
        client_name: &str,
    ) -> bool {
        let owner = self.peer.clone();
        let applied = self.connector.apply_config(
            config,
            client_name,
            owner.as_ref(),
            self.peer_ip,
            self.origin,
            Instant::now(),
        );
        let applied = match applied {
            Ok(applied) => applied,
            Err(refused) => return send(socket, refused.message()),
        };
        let first = applied.token.is_some();
        let answer = Message::ConfigApplied {
            token: applied.token.map(Secret::new),
            added: applied.added,
        };
        if !send(socket, answer) {
            return false;
        }
        if first {
            // The first owner follows the machines it has just set up.
            self.meet_new_machines();
            for part in &mut self.machines {
                part.subscribe();
            }
            if let Some(place) = &self.place {
                // The first owner of a maintenance connector: the table has a place for it.
                let _ = place.authenticate(true);
            }
            self.close = Some(self.connector.register_session(client_name));
            self.maintenance_epoch = None;
            self.peer = Some(Peer::new(client_name, Role::Owner));
        }
        true
    }

    /// An owner call of `peer` (the gate checked the role); false when the connection closes.
    pub(super) fn on_owner_call(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
    ) -> bool {
        let answer = match message {
            Message::GetConfig => match self.connector.config() {
                Some(config) => Message::Config { config },
                None => {
                    curvyo_connector_core::refusal(curvyo_connector_core::ErrorCode::Maintenance)
                }
            },
            Message::IssueCode { client_name, role } => {
                match self
                    .connector
                    .issue_code_for(&client_name, role, &peer.name, Instant::now())
                {
                    Ok((code, expires_in_s)) => Message::CodeIssued {
                        code: Secret::new(code),
                        expires_in_s,
                    },
                    Err(refused) => refused.message(),
                }
            }
            Message::ListClients => Message::Clients {
                clients: self.connector.list_clients(),
            },
            Message::RevokeClient { name } => match self.connector.revoke(&name, &peer.name) {
                Ok(()) => Message::ClientRevoked { name },
                Err(refused) => refused.message(),
            },
            Message::GetLog { log, last } => Message::LogLines {
                log,
                lines: self.connector.log_lines(last),
            },
            Message::GetLogSince { log, n } => Message::LogLines {
                log,
                lines: self.connector.log_since(n),
            },
            // A caller through the cloud gets no token: it reaches the connector by its room.
            Message::Rotate => {
                match self
                    .connector
                    .rotate(&peer.name, peer.role, self.cloud.is_none())
                {
                    Ok(rotation) => Message::Rotated {
                        token: rotation
                            .token
                            .map(|t| curvyo_connector_core::Secret::new(t.to_hex().to_string())),
                        spki_sha256: rotation.spki.to_hex(),
                        identity_next: crate::cloud::runtime::rotate(&self.connector),
                        unpaired: rotation.unpaired,
                    },
                    Err(e) => curvyo_connector_core::Message::Error {
                        code: curvyo_connector_core::ErrorCode::WrongState,
                        message: format!("Could not rotate the credentials: {e}."),
                    },
                }
            }
            Message::Enrol { url, replace } => return self.on_enrol(socket, &url, replace, peer),
            Message::CancelEnrol => {
                if let Some(enrolment) = &self.enrolment {
                    enrolment.cancel();
                }
                return true;
            }
            Message::Reset { connector_name } => {
                return self.on_reset(socket, &connector_name, peer);
            }
            Message::Shutdown { stop_running } => {
                return self.on_shutdown(socket, stop_running, peer);
            }
            _ => super::not_accepted(),
        };
        send(socket, answer)
    }

    /// `Enrol` (§d.2.4): on the local network or the connector's host only (management that can
    /// lock an owner out stays off the cloud, **Proposal**); one enrolment per connection. Its
    /// answers follow from [`Self::flush_enrolment`].
    fn on_enrol(&mut self, socket: &mut Socket, url: &str, replace: bool, peer: &Peer) -> bool {
        if self.cloud.is_some() {
            return send(
                socket,
                Message::Error {
                    code: curvyo_connector_core::ErrorCode::WrongState,
                    message: "Enrol on the local network or on the connector's computer."
                        .to_owned(),
                },
            );
        }
        if self.enrolment.is_some() {
            return send(
                socket,
                Message::Error {
                    code: curvyo_connector_core::ErrorCode::WrongState,
                    message: "An enrolment runs on this connection.".to_owned(),
                },
            );
        }
        match crate::cloud::begin_enrolment(&self.connector, url, replace, (&peer.name, peer.role))
        {
            Ok(enrolment) => {
                self.enrolment = Some(enrolment);
                true
            }
            Err(answer) => send(socket, *answer),
        }
    }

    /// The enrolment's answers in order; it ends with `Enrolled` or `EnrolFailed`.
    pub(super) fn flush_enrolment(&mut self, socket: &mut Socket) -> bool {
        let Some(enrolment) = &self.enrolment else {
            return true;
        };
        let mut over = false;
        let mut answers = Vec::new();
        loop {
            match enrolment.messages.try_recv() {
                Ok(message) => {
                    over |= matches!(
                        message,
                        Message::Enrolled { .. } | Message::EnrolFailed { .. }
                    );
                    answers.push(message);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    over = true;
                    break;
                }
            }
        }
        if over {
            self.enrolment = None;
        }
        answers.into_iter().all(|m| send(socket, m))
    }

    /// `Shutdown`: refused with `WrongState` while a job or a go to point would be stopped and
    /// `stop_running` is false; otherwise `ShuttingDown` goes out, then the main thread is asked
    /// to take the SIGTERM path and exit (ADR 0107 decision 9).
    fn on_shutdown(&mut self, socket: &mut Socket, stop_running: bool, peer: &Peer) -> bool {
        // Closed first, asked then, so no job starts between the answer and the exit; a refusal
        // opens the machines again.
        let closing = self.connector.close_for_starts();
        if let Err(refused) = self.connector.check_shutdown(stop_running) {
            return send(socket, refused.message());
        }
        closing.keep();
        let _ = send(socket, Message::ShuttingDown);
        let _ = socket.flush();
        self.connector.log_shutdown(&peer.name);
        self.connector.request_exit(ExitReason::Shutdown {
            by: peer.name.clone(),
        });
        false
    }

    /// `Reset`: a running job is stopped as on SIGTERM, `ResetDone` goes out, then the main thread
    /// is asked to shut down and empty the state directory (ADR 0071 decision 4, A19).
    fn on_reset(&mut self, socket: &mut Socket, connector_name: &str, peer: &Peer) -> bool {
        if let Err(refused) = self.connector.check_reset(connector_name) {
            return send(socket, refused.message());
        }
        if self
            .connector
            .stop_for_exit(Instant::now(), Some(&peer.name))
            .is_some()
        {
            self.connector.await_exit_stop();
        }
        let _ = send(socket, Message::ResetDone);
        let _ = socket.flush();
        self.connector.request_exit(ExitReason::Reset {
            by: peer.name.clone(),
        });
        false
    }
}
