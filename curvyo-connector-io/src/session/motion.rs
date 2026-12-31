//! How a connection relays the motion commands Home, Jog and Go to point to the hub (`specs/0118`).

use std::time::Instant;

use curvyo_connector_core::{Message, Peer};

use super::{MachinePart, Socket, send};

impl MachinePart {
    /// `Home`, `Jog`, `JogKeep`, `JogStop` or `GoToPoint` from the logged-in `peer`. A connection that started
    /// a hold the connector took remembers it, so closing it ends the hold at once (criterion 18).
    pub(super) fn on_motion(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
        now: Instant,
    ) -> bool {
        let is_home = matches!(message, Message::Home | Message::GoToPoint { .. });
        let answers = match message {
            Message::Home => self.hub.home(peer, now),
            point @ Message::GoToPoint { .. } => self.hub.go_to_point(point, peer, now),
            fire @ (Message::FireTest { .. } | Message::Probe { .. }) => {
                // The answer `FireEnded` comes later on this connection's own channel.
                match self.hub.fire_test(self.connection, fire, peer, now) {
                    crate::hub::FireStart::Answer(answer) => vec![*answer],
                    crate::hub::FireStart::Wait(receiver) => {
                        self.fire_wait = Some(receiver);
                        Vec::new()
                    }
                }
            }
            other => {
                let answers = self.hub.jog_on(self.connection, other, peer, now);
                self.holding = self.hub.holds_jog(self.connection);
                answers
            }
        };
        if is_home || answers.iter().any(|m| matches!(m, Message::Status { .. })) {
            self.limiter.answered(now);
        }
        answers.into_iter().all(|m| send(socket, m))
    }
}
