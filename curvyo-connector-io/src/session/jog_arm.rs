//! How a connection relays `ArmJog`, `DisarmJog` and `GetJogArm` to the hub (ADR 2sak).

use std::time::Instant;

use curvyo_connector_core::{ArmChange, Peer};

use super::{Session, Socket, send};

impl Session {
    /// An arm call of the logged-in `peer`; the origin is what its `Hello` and its address say.
    pub(super) fn on_arm(&mut self, socket: &mut Socket, change: ArmChange, peer: &Peer) -> bool {
        let answer = self.hub.jog_arm(change, peer, self.origin, Instant::now());
        send(socket, answer)
    }
}
