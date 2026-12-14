//! A session's setup and owner calls (A6, A9 to A11, A16, A18, A19): the access gate has let them
//! through; this sends each to the hub and answers.

use std::time::Instant;

use curvyo_connector_core::{ConnectorConfig, Message, Peer, Role, Secret};

use super::{Session, Socket, send};
use crate::hub::ExitReason;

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
        let applied = self.hub.apply_config(
            config,
            client_name,
            owner.as_ref(),
            self.peer_ip,
            self.origin,
            Instant::now(),
        );
        match applied {
            Err(refused) => send(socket, refused.message()),
            Ok(None) => send(socket, Message::ConfigApplied { token: None }),
            Ok(Some(token)) => {
                let answer = Message::ConfigApplied {
                    token: Some(Secret::new(token)),
                };
                if !send(socket, answer) {
                    return false;
                }
                if self.updates.is_none() {
                    self.updates = Some(self.hub.subscribe());
                }
                self.close = Some(self.hub.register_session(client_name));
                self.maintenance_epoch = None;
                self.peer = Some(Peer::new(client_name, Role::Owner));
                true
            }
        }
    }

    /// An owner call of `peer` (the gate checked the role); false when the connection closes.
    pub(super) fn on_owner_call(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
    ) -> bool {
        let answer = match message {
            Message::GetConfig => match self.hub.config() {
                Some(config) => Message::Config { config },
                None => {
                    curvyo_connector_core::refusal(curvyo_connector_core::ErrorCode::Maintenance)
                }
            },
            Message::IssueCode { client_name, role } => {
                match self
                    .hub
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
                clients: self.hub.list_clients(),
            },
            Message::RevokeClient { name } => match self.hub.revoke(&name, &peer.name) {
                Ok(()) => Message::ClientRevoked { name },
                Err(refused) => refused.message(),
            },
            Message::GetLog { log, last } => Message::LogLines {
                lines: self.hub.log_lines(log, last),
            },
            Message::Reset { connector_name } => {
                return self.on_reset(socket, &connector_name, peer);
            }
            Message::Shutdown { stop_running } => {
                return self.on_shutdown(socket, stop_running, peer);
            }
            other => other,
        };
        send(socket, answer)
    }

    /// `Shutdown`: refused with `WrongState` while a job or a go to point would be stopped and
    /// `stop_running` is false; otherwise `ShuttingDown` goes out, then the main thread is asked
    /// to take the SIGTERM path and exit (ADR 0107 decision 9).
    fn on_shutdown(&mut self, socket: &mut Socket, stop_running: bool, peer: &Peer) -> bool {
        if let Err(refused) = self.hub.check_shutdown(stop_running) {
            return send(socket, refused.message());
        }
        let _ = send(socket, Message::ShuttingDown);
        let _ = socket.flush();
        self.hub.log_shutdown(&peer.name);
        self.hub.request_exit(ExitReason::Shutdown {
            by: peer.name.clone(),
        });
        false
    }

    /// `Reset`: a running job is stopped as on SIGTERM, `ResetDone` goes out, then the main thread
    /// is asked to shut down and empty the state directory (ADR 0071 decision 4, A19).
    fn on_reset(&mut self, socket: &mut Socket, connector_name: &str, peer: &Peer) -> bool {
        if let Err(refused) = self.hub.check_reset(connector_name) {
            return send(socket, refused.message());
        }
        if self.hub.stop_for_exit(Instant::now()).is_some() {
            self.hub.await_exit_stop();
        }
        let _ = send(socket, Message::ResetDone);
        let _ = socket.flush();
        self.hub.request_exit(ExitReason::Reset {
            by: peer.name.clone(),
        });
        false
    }
}
