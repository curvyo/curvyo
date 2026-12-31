//! A session over a channel through the cloud (`specs/yccg-cloud` adrs.md §d.2.5): the peer is
//! the member the Noise handshake authenticated, its role from the machine room's keyring, its
//! name the `Hello`'s `client_name` followed by the first group of its fingerprint.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use curvyo_connector_core::{ClientKind, ErrorCode, Message, Peer, Role};

use super::{MAX_NAME, Session, Socket, error, send};
use crate::connector::Connector;
use crate::hub::Origin;

pub(crate) use super::socket::ChannelPipe;

/// How long a channel's app may take to send its `Hello`.
const CHANNEL_HELLO: Duration = Duration::from_secs(10);

/// The member behind a channel, by the connector's own replay of the machine room's keyring.
#[derive(Debug, Clone)]
pub(crate) struct CloudPeer {
    /// Its member id in 64 hex.
    pub member: String,
    /// The first group of its fingerprint, `K3QF`.
    pub group: String,
    /// Owner for an admin of the room, member for a member.
    pub role: Role,
    /// The peer as the session named it after the `Hello`, for the link's priority frames.
    pub named: Arc<Mutex<Option<Peer>>>,
}

impl CloudPeer {
    /// `Marc's browser (K3QF)`: the self-declared name, without control characters and cut at
    /// 64 characters, then the fingerprint group; a client without a name is `app (K3QF)`.
    #[must_use]
    pub fn name(&self, client_name: Option<&str>) -> String {
        let own: String = client_name
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_NAME)
            .collect();
        let own = own.trim();
        let own = if own.is_empty() { "app" } else { own };
        format!("{own} ({})", self.group)
    }
}

/// Serves one authenticated channel until the app closes it, the link drops the pipe or the
/// connector shuts down; its end is a LAN connection's end (J1, J2).
pub(crate) fn serve_channel(
    pipe: ChannelPipe,
    cloud: CloudPeer,
    connector: Arc<Connector>,
    shutdown: &AtomicBool,
) {
    let origin = Origin {
        kind: ClientKind::App,
        local: false,
    };
    let mut session = Session::new(connector, IpAddr::V4(Ipv4Addr::UNSPECIFIED), origin, None);
    session.cloud = Some(cloud);
    let mut socket = Socket::channel(pipe);
    session.run(&mut socket, Instant::now() + CHANNEL_HELLO, shutdown);
    if let Some(peer) = &session.peer {
        session
            .connector
            .debug_notice(format!("Channel of {} closed", peer.name));
    }
    session.end();
}

impl Session {
    /// The `Hello` on a channel: the peer is who the channel authenticated, told to the app as
    /// on the LAN, then the list and the status.
    pub(super) fn cloud_hello(&mut self, socket: &mut Socket, hello: &Message) -> bool {
        let Some(cloud) = self.cloud.clone() else {
            return true;
        };
        let (client_name, heads) = match hello {
            Message::Hello {
                client_name,
                keyring_heads,
                ..
            } => (client_name.as_deref(), keyring_heads.as_slice()),
            _ => (None, [].as_slice()),
        };
        self.cloud_heads = heads
            .iter()
            .filter_map(|h| crate::hex::decode(h).and_then(|b| <[u8; 32]>::try_from(b).ok()))
            .collect();
        let name = cloud.name(client_name);
        self.connector.cloud_peer(&name, &cloud.member);
        self.connector
            .debug_notice(format!("Channel of {name} opened"));
        self.become_cloud(socket, name, cloud.role)
    }

    /// `Pair` and `Auth` have no meaning on a channel: the channel is the authentication.
    pub(super) fn refuse_on_channel(&self, socket: &mut Socket, message: &Message) -> Option<bool> {
        let lan_only = matches!(
            message,
            Message::Pair { .. } | Message::Auth { .. } | Message::EditConfig { .. }
        );
        (self.cloud.is_some() && lan_only).then(|| {
            send(
                socket,
                error(
                    ErrorCode::UnknownType,
                    "This message is not taken through the cloud.",
                ),
            )
        })
    }

    fn become_cloud(&mut self, socket: &mut Socket, name: String, role: Role) -> bool {
        if !self.become_authenticated(socket, name, role, false) {
            return false;
        }
        if let (Some(peer), Some(cloud)) = (self.peer.as_mut(), self.cloud.as_ref()) {
            peer.member = Some(cloud.member.clone());
            *cloud.named.lock().unwrap_or_else(PoisonError::into_inner) = Some(peer.clone());
        }
        self.send_machines(socket, std::time::Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_channel_peer_is_named_by_itself_and_its_fingerprint() {
        let peer = CloudPeer {
            member: "ab".repeat(32),
            group: "K3QF".into(),
            role: Role::Member,
            named: Arc::new(Mutex::new(None)),
        };
        assert_eq!(peer.name(Some("Marc's browser")), "Marc's browser (K3QF)");
        assert_eq!(peer.name(Some("a\tb\nc")), "abc (K3QF)");
        assert_eq!(peer.name(None), "app (K3QF)");
        assert_eq!(
            peer.name(Some(&"x".repeat(100))),
            format!("{} (K3QF)", "x".repeat(64))
        );
    }
}
