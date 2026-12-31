//! A connection's part in one machine: what it follows there, what it waits for and what it holds.

use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use curvyo_connector_core::{ArmChange, ErrorCode, Message, Peer};
use uuid::Uuid;

use super::{Socket, error, send, starts_motion_or_job};
use crate::hub::{Hub, Origin, PointsStart, ReadStart};
use crate::status_limit::StatusLimiter;

/// What one connection has to do with one machine.
pub(super) struct MachinePart {
    pub(super) hub: Arc<Hub>,
    /// The connection's number, unique in the process: a hold belongs to one connection.
    pub(super) connection: u64,
    /// The machine's events, from the first `GetStatus` on.
    pub(super) updates: Option<Receiver<Message>>,
    pub(super) limiter: StatusLimiter,
    /// The jobs this connection announced.
    submitted: Vec<Uuid>,
    /// This connection started a held jog and has not released it: closing ends it (J4).
    pub(super) holding: bool,
    /// The answer of a `ReadSettings` this connection waits for.
    pub(super) read_wait: Option<Receiver<Message>>,
    /// The fire step this connection asked for and waits to see end (ADR p4a3 decision 10).
    pub(super) fire_wait: Option<Receiver<Message>>,
    /// The answer of a `WriteSettings` this connection waits for.
    pub(super) write_wait: Option<Receiver<Message>>,
    /// The answer of a `ReadPoints` or `SetPoint` this connection waits for.
    pub(super) points_wait: Option<Receiver<Message>>,
    /// The cause of a pin word the controller refused, for the `SetOutput` this connection sent.
    pub(super) output_wait: Option<Receiver<Message>>,
    /// The tasks this connection follows once it asked for them.
    pub(super) service_updates: Option<Receiver<Message>>,
    /// The config pushes of a connection that sent `GetMachineConfig`.
    pub(super) config_updates: Option<Receiver<Message>>,
    /// The tool table pushes of a connection that sent `GetToolTable`.
    pub(super) tool_table_updates: Option<Receiver<Message>>,
    /// The client asked for the units form of the maintenance tasks (MM11).
    pub(super) service_units: bool,
    /// The add-ons this connection follows once it sent `GetAddons` (ADR gy9m R8).
    pub(super) addon_updates: Option<Receiver<Message>>,
}

impl MachinePart {
    pub(super) fn new(hub: Arc<Hub>, connection: u64) -> Self {
        Self {
            hub,
            connection,
            updates: None,
            limiter: StatusLimiter::default(),
            submitted: Vec::new(),
            holding: false,
            read_wait: None,
            fire_wait: None,
            write_wait: None,
            points_wait: None,
            output_wait: None,
            service_updates: None,
            config_updates: None,
            tool_table_updates: None,
            service_units: false,
            addon_updates: None,
        }
    }

    /// From now on the connection gets the machine's events.
    pub(super) fn subscribe(&mut self) {
        if self.updates.is_none() {
            self.updates = Some(self.hub.subscribe());
        }
    }

    /// The first `GetStatus`: from now on the session gets the machine's events, first the job
    /// list and the status (`specs/0132` L3).
    fn follow(&mut self, socket: &mut Socket, peer: &Peer, now: Instant) -> bool {
        self.subscribe();
        let answers = self.hub.handle_message(Message::GetStatus, peer, now);
        self.limiter.answered(now);
        send(socket, self.hub.job_list())
            && answers
                .into_iter()
                .all(|m| send(socket, self.addon_form(m)))
    }

    /// What the end of a connection undoes on this machine: a job still arriving, a leased frame, a
    /// fire step, a held jog, an input hook. A machine this connection asked nothing of is not touched.
    pub(super) fn end(&mut self, peer: Option<&Peer>) {
        let now = Instant::now();
        if !self.submitted.is_empty() {
            self.hub.client_disconnected(&self.submitted, now);
        }
        // A closed connection that holds a looped frame stops it at once (ADR zc4t decision 3).
        self.hub.frame_loop_gone(self.connection, now);
        let Some(peer) = peer else { return };
        if self.fire_wait.is_some() {
            // A closed connection ends the fire step it started at once (ADR p4a3 decision 10).
            self.hub.fire_gone(self.connection, peer, now);
        }
        if self.holding && self.hub.holds_jog(self.connection) {
            // A closed connection ends the hold it started at once (`specs/0118` criterion 18).
            let _ = self
                .hub
                .jog_on(self.connection, Message::JogStop, peer, now);
        }
        if peer.hook && self.hub.is_jogged_by(&peer.name) {
            self.hub.hook_gone(now);
        }
    }

    /// Sends the machine's events; a `Welcome` equal to `welcomed` is one another machine told
    /// already.
    pub(super) fn flush(
        &mut self,
        socket: &mut Socket,
        welcomed: &mut Option<Message>,
        now: Instant,
    ) -> bool {
        if let Some(updates) = &self.updates {
            while let Ok(message) = updates.try_recv() {
                if matches!(message, Message::Welcome { .. }) {
                    if welcomed.as_ref() == Some(&message) {
                        continue;
                    }
                    *welcomed = Some(message.clone());
                }
                if matches!(message, Message::Welcome { .. } | Message::JobList { .. }) {
                    // A changed controller and every change of the list go out at once, in
                    // order, before the status that follows.
                    if !send(socket, message) {
                        return false;
                    }
                } else {
                    self.limiter.push(message);
                }
            }
        }
        if !self.flush_service(socket)
            || !self.flush_machine_config(socket)
            || !self.flush_tool_table(socket)
            || !self.flush_addons(socket)
        {
            return false;
        }
        match self.limiter.due(now) {
            Some(status) => send(socket, self.addon_form(status)),
            None => true,
        }
    }

    fn on_read_points(&mut self, socket: &mut Socket, start: PointsStart) -> bool {
        match start {
            PointsStart::Answer(answer) => send(socket, *answer),
            PointsStart::Wait(receiver) => {
                self.points_wait = Some(receiver);
                true
            }
        }
    }

    fn on_read_settings(&mut self, socket: &mut Socket, now: Instant) -> bool {
        match self.hub.read_settings(now) {
            ReadStart::Answer(answer) => send(socket, *answer),
            ReadStart::Wait(receiver) => {
                self.read_wait = Some(receiver);
                true
            }
        }
    }

    /// A message of the logged-in `peer` about this machine.
    pub(super) fn on_message(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
        origin: Origin,
    ) -> bool {
        let now = Instant::now();
        if let Some(answer) = self.hub.stop_only_answer(&message, now) {
            return send(socket, answer);
        }
        // A start or a move between two setting lines would take their `ok`s.
        if starts_motion_or_job(&message) && self.hub.settings_write_in_flight() {
            let text = "Settings are being written; try again in a moment.";
            return send(socket, error(ErrorCode::WrongState, text));
        }
        match message {
            Message::GetStatus if self.updates.is_none() => self.follow(socket, peer, now),
            Message::Home
            | Message::Jog { .. }
            | Message::JogBy { .. }
            | Message::JogKeep
            | Message::JogStop
            | Message::MovePath { .. }
            | Message::FireTest { .. }
            | Message::Probe { .. }
            | Message::SetZero { .. }
            | Message::GoToPoint { .. } => self.on_motion(socket, message, peer, now),
            Message::SetOutput { output, value } => {
                self.on_set_output(socket, (output, value), peer, now)
            }
            Message::ArmJog => self.on_arm(socket, ArmChange::Arm, peer, origin),
            Message::DisarmJog => self.on_arm(socket, ArmChange::Disarm, peer, origin),
            Message::GetJogArm => self.on_arm(socket, ArmChange::Status, peer, origin),
            Message::Unlock => {
                let status = self.hub.unlock(peer, now);
                self.limiter.answered(now);
                send(socket, status)
            }
            other => self.on_settings_message(socket, other, peer, origin),
        }
    }

    /// The controller's settings, points and locks; the rest goes on to the records.
    fn on_settings_message(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
        origin: Origin,
    ) -> bool {
        let now = Instant::now();
        match message {
            Message::ReadSettings => self.on_read_settings(socket, now),
            Message::ReadPoints => {
                let start = self.hub.read_points(now);
                self.on_read_points(socket, start)
            }
            Message::SetPoint { key, how } => {
                let start = self.hub.set_point(key, how, &peer.name, now);
                self.on_read_points(socket, start)
            }
            Message::WriteSettings {
                rows,
                reason,
                file_base,
            } => self.on_write_settings(socket, (rows, reason, file_base), peer, now),
            Message::LockSettings { keys, all } => {
                send(socket, self.hub.lock_settings(keys, all, peer, origin))
            }
            Message::UnlockSettings { keys, all } => {
                send(socket, self.hub.unlock_settings(keys, all, peer, origin))
            }
            Message::GetSettingsLocks => send(socket, self.hub.settings_locks()),
            other => self.on_record_message(socket, other, peer, now),
        }
    }

    /// What is kept of the machine: tasks, config, tools, add-ons, log; the rest is about jobs.
    fn on_record_message(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
        now: Instant,
    ) -> bool {
        match message {
            Message::GetServiceTasks { .. }
            | Message::AddServiceTask { .. }
            | Message::EditServiceTask { .. }
            | Message::RemoveServiceTask { .. }
            | Message::MarkServiceDone { .. } => self.on_service(socket, message, peer),
            Message::GetMachineConfig | Message::SetMachineConfig { .. } => {
                self.on_machine_config(socket, message, peer)
            }
            Message::GetToolTable | Message::SetToolTable { .. } => {
                self.on_tool_table(socket, message, peer)
            }
            Message::GetAddons => self.on_get_addons(socket),
            Message::GetLog { log, last } => {
                let lines = self.hub.log_lines(last);
                send(socket, Message::LogLines { log, lines })
            }
            Message::GetLogSince { log, n } => {
                let lines = self.hub.log_since(n);
                send(socket, Message::LogLines { log, lines })
            }
            other => self.on_job_message(socket, other, peer, now),
        }
    }

    fn on_job_message(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
        now: Instant,
    ) -> bool {
        if let Message::SubmitJob { job_id, .. } = &message {
            self.submitted.push(*job_id);
        }
        let answers = if crate::hub::is_frame_loop(&message) {
            self.hub.frame_loop_on(self.connection, message, peer, now)
        } else {
            // A frame that lights the laser runs under the lease of this connection.
            self.hub
                .handle_message_on(self.connection, message, peer, now)
        };
        if answers.iter().any(|m| matches!(m, Message::Status { .. })) {
            self.limiter.answered(now);
        }
        answers
            .into_iter()
            .all(|m| send(socket, self.addon_form(m)))
    }
}
