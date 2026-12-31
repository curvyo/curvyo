//! How a connection relays `ArmJog`, `DisarmJog` and `GetJogArm` to the hub (ADR 2sak).

use std::time::Instant;

use curvyo_connector_core::{ArmChange, Peer};

use super::{MachinePart, Socket, send};
use crate::hub::Origin;

impl MachinePart {
    /// An arm call of the logged-in `peer`; the origin is what its `Hello` and its address say.
    pub(super) fn on_arm(
        &self,
        socket: &mut Socket,
        change: ArmChange,
        peer: &Peer,
        origin: Origin,
    ) -> bool {
        let answer = self.hub.jog_arm(change, peer, origin, Instant::now());
        send(socket, answer)
    }
}
