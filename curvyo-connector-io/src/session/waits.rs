//! The answers a connection waits for, because the controller gives them later.

use std::time::Instant;

use curvyo_connector_core::{ErrorCode, Peer};

use super::socket::Socket;
use super::{MachinePart, error, send};

impl MachinePart {
    /// Sends what has arrived; false when the socket is gone.
    pub(super) fn flush_waits(&mut self, socket: &mut Socket) -> bool {
        if let Some(wait) = &self.fire_wait
            && let Ok(answer) = wait.try_recv()
        {
            self.fire_wait = None;
            if !send(socket, answer) {
                return false;
            }
        }
        if let Some(wait) = &self.read_wait
            && let Ok(answer) = wait.try_recv()
        {
            self.read_wait = None;
            if !send(socket, answer) {
                return false;
            }
        }
        if let Some(wait) = &self.write_wait
            && let Ok(answer) = wait.try_recv()
        {
            self.write_wait = None;
            if !send(socket, answer) {
                return false;
            }
        }
        if let Some(wait) = &self.points_wait
            && let Ok(answer) = wait.try_recv()
        {
            self.points_wait = None;
            if !send(socket, answer) {
                return false;
            }
        }
        if let Some(wait) = &self.output_wait {
            match wait.try_recv() {
                Ok(answer) => {
                    self.output_wait = None;
                    if !send(socket, answer) {
                        return false;
                    }
                }
                // the controller said ok (shown as `Addons.pins`) or was lost: nothing to tell
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.output_wait = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        true
    }

    /// `SetOutput`: a refusal at once, a pin's cause when the controller answers.
    pub(super) fn on_set_output(
        &mut self,
        socket: &mut Socket,
        (output, value): (u16, u8),
        peer: &Peer,
        now: Instant,
    ) -> bool {
        match self.hub.set_output(output, value, peer, now) {
            crate::hub::OutputStart::Done(answers) => answers.into_iter().all(|m| send(socket, m)),
            crate::hub::OutputStart::Wait(receiver) => {
                self.output_wait = Some(receiver);
                true
            }
        }
    }

    /// `WriteSettings`: the rows are checked, then the hub takes them (or answers at once).
    pub(super) fn on_write_settings(
        &mut self,
        socket: &mut Socket,
        (rows, reason, file_base): (
            Vec<curvyo_connector_core::SettingWrite>,
            Option<curvyo_connector_core::WriteReason>,
            Option<curvyo_connector_core::ini::FileHash>,
        ),
        peer: &Peer,
        now: Instant,
    ) -> bool {
        if let Err(e) = curvyo_connector_core::check_rows(&rows) {
            return send(socket, error(ErrorCode::Malformed, &e.to_string()));
        }
        match self
            .hub
            .write_settings(rows, reason, file_base, &peer.name, now)
        {
            crate::hub::WriteStart::Answer(answer) => send(socket, *answer),
            crate::hub::WriteStart::Wait(receiver) => {
                self.write_wait = Some(receiver);
                true
            }
        }
    }
}
