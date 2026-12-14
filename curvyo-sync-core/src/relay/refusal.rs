//! Refusing a connection: the reason as its protocol can read it, the `Refused` frame, the close
//! and the forgetting.

use super::{Relay, RelayOutput};
use crate::frame::{ClientFrame, ConnectionId, RefusalReason, RelayFrame};

impl Relay {
    /// The first frame of a connection the limits refused at connect, `bytes`: a protocol 4
    /// `Hello` gets `Refused{reason}` and a close; anything else (a `Hello` of protocol 1 to 3,
    /// which cannot read the reason, or another frame) a close without a frame.
    pub(super) fn refused_at_first(
        &mut self,
        connection: ConnectionId,
        reason: RefusalReason,
        bytes: &[u8],
        out: &mut Vec<RelayOutput>,
    ) {
        let protocol_4 = matches!(
            ClientFrame::decode(bytes),
            Ok(ClientFrame::Hello { protocol, .. }) if protocol >= 4
        ) || matches!(
            ClientFrame::decode(bytes),
            Ok(ClientFrame::Ticket { .. } | ClientFrame::DeviceGroup { .. })
        );
        if protocol_4 {
            self.refuse(connection, reason, out);
        } else {
            out.push(RelayOutput::Close { connection });
            out.extend(self.disconnect(connection));
        }
    }

    /// Sends `Refused`, closes and forgets the connection.
    pub(super) fn refuse(
        &mut self,
        connection: ConnectionId,
        reason: RefusalReason,
        out: &mut Vec<RelayOutput>,
    ) {
        // A connection of protocol 1 to 3 cannot read the reasons of 4: it reads `protocol`.
        let reason = if matches!(
            reason,
            RefusalReason::LoginRequired | RefusalReason::AccountDisabled
        ) && self.protocols.get(&connection).is_some_and(|p| *p < 4)
        {
            RefusalReason::Protocol
        } else {
            reason
        };
        out.push(RelayOutput::Send {
            connection,
            frame: RelayFrame::Refused { reason },
        });
        out.push(RelayOutput::Close { connection });
        out.extend(self.disconnect(connection));
    }

    /// Forgets connections a room closed (removed members, ADR 0031 decision 6a).
    pub(super) fn close_removed(&mut self, out: &mut [RelayOutput]) {
        let closed: Vec<ConnectionId> = out
            .iter()
            .filter_map(|output| match output {
                RelayOutput::Close { connection } => Some(*connection),
                _ => None,
            })
            .collect();
        for connection in closed {
            self.forget(connection);
        }
    }
}
