//! A session's login by token, from `Auth` to the first job list.

use std::time::Instant;

use curvyo_connector_core::{ClientKind, ErrorCode, Message, Peer, Role};

use super::{Session, Socket, error, send};

impl Session {
    pub(super) fn on_auth(
        &mut self,
        socket: &mut Socket,
        token: &str,
        member: Option<&str>,
    ) -> bool {
        let (name, role, hook, renewed) = match self.hub.login(token, self.peer_ip) {
            crate::hub::AuthAnswer::Accepted {
                name,
                role,
                hook,
                renewed,
            } => (name, role, hook, renewed),
            crate::hub::AuthAnswer::Expired => {
                return send(
                    socket,
                    error(
                        ErrorCode::TokenExpired,
                        "This token expired; pair this computer again.",
                    ),
                );
            }
            crate::hub::AuthAnswer::Unknown => {
                return send(
                    socket,
                    error(ErrorCode::PairingRequired, "This token is not paired."),
                );
            }
        };
        self.limiter.answered(Instant::now());
        if let Some(member) = member.filter(|m| curvyo_connector_core::cloud::is_hex64(m)) {
            self.hub.bind_member(&name, member);
        }
        if hook {
            // The kind comes from the client's record, whatever its `Hello` said (ADR 2sak).
            self.origin.kind = ClientKind::Hook;
        }
        if !self.become_authenticated(socket, name, role, hook) {
            return false;
        }
        if let Some(token) = renewed {
            let renewal = Message::TokenRenewed {
                token: curvyo_connector_core::Secret::new(token.to_hex().to_string()),
            };
            if !send(socket, renewal) {
                return false;
            }
        }
        self.send_list_and_status(socket)
    }

    /// `KeyringEntries` (§d.2.5): queued for the cloud link, which checks them; no answer when
    /// they are queued.
    pub(super) fn on_keyring_entries(&mut self, socket: &mut Socket, entries: &[String]) -> bool {
        match self.hub.hand_keyring(entries) {
            crate::hub::HandOver::Queued => true,
            crate::hub::HandOver::Malformed => send(
                socket,
                error(ErrorCode::Malformed, "KeyringEntries: not hex or too many."),
            ),
            crate::hub::HandOver::NoLink => send(
                socket,
                error(ErrorCode::WrongState, "This connector has no cloud link."),
            ),
        }
    }

    /// The job list, then the current status: a connection starts with both (`specs/0132` L3).
    pub(super) fn send_list_and_status(&mut self, socket: &mut Socket) -> bool {
        send(socket, self.hub.job_list()) && send(socket, self.addon_form(self.hub.status()))
    }

    /// The connection is now `name` with `role`: it gets the statuses and is told who it is.
    pub(super) fn become_authenticated(
        &mut self,
        socket: &mut Socket,
        name: String,
        role: Role,
        hook: bool,
    ) -> bool {
        if let Some(place) = &self.place
            && place.authenticate(role == Role::Owner) == crate::slots::Admission::Busy
        {
            let _ = send(
                socket,
                error(
                    ErrorCode::Busy,
                    "The connector holds as many connections as it takes.",
                ),
            );
            return false;
        }
        if self.updates.is_none() {
            self.updates = Some(self.hub.subscribe());
        }
        self.close = Some(self.hub.register_session(&name));
        self.maintenance_epoch = None;
        self.peer = Some(if hook {
            Peer::input_hook(name.clone(), role)
        } else {
            Peer::new(name.clone(), role)
        });
        send(
            socket,
            Message::Authenticated {
                client_name: name,
                role,
            },
        )
    }
}
