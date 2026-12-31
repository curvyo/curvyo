//! The machine a connection speaks to (ADR r7rs): it is learnt from `Machines`, named on every
//! request about a machine and checked on every event.

use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ErrorCode, Machine, MachineId, MachineSummary, Message, Options, Scope, StartRule, scope,
};

use super::{ClientError, Connection, connect_on};
use crate::frames::{self, Frame, Named};
use crate::pin_verifier::PinMode;
use crate::spki::SpkiHash;
use crate::token::Token;

impl Connection {
    /// The machine this connection speaks to, once the connector listed it.
    #[must_use]
    pub fn machine(&self) -> Option<MachineId> {
        self.machine
    }

    pub(super) fn address_of(&self, frame: &Frame) -> Result<Option<MachineId>, ClientError> {
        match frame {
            Frame::Core(message) if scope(message) == Scope::Machine => {
                if self.machine.is_none() && !self.takes_only {
                    return Err(ClientError::NoMachinePicked);
                }
                Ok(self.machine)
            }
            _ => Ok(None),
        }
    }

    /// Reads one frame's text: `None` for an event of another machine.
    pub(super) fn take(&mut self, text: &str) -> Result<Option<Frame>, ClientError> {
        let Named { machine, frame } =
            frames::decode_named(text).map_err(|e| ClientError::Protocol(e.to_string()))?;
        if let Frame::Core(message) = &frame {
            if scope(message) == Scope::Machine {
                if machine.is_none() {
                    return Err(ClientError::Protocol(
                        "an event without a machine".to_owned(),
                    ));
                }
                if (self.machine.is_some() || !self.takes_only) && machine != self.machine {
                    return Ok(None);
                }
            }
            if let Message::Machines { machines } = message {
                if let [only] = machines.as_slice()
                    && self.takes_only
                {
                    self.machine = Some(only.id);
                }
                self.machines.clone_from(machines);
                self.greet_machine();
            }
        }
        Ok(Some(frame))
    }

    /// The machine this connection speaks to as the last list showed it; `None` when it is not
    /// picked or no longer listed.
    #[must_use]
    pub fn listed_machine(&self) -> Option<&MachineSummary> {
        self.machines.iter().find(|m| Some(m.id) == self.machine)
    }

    fn greet_machine(&mut self) {
        let mine = self.listed_machine();
        let controller = mine.and_then(|m| m.controller.clone());
        let formats = mine.and_then(|m| m.formats.clone());
        let frame = mine.and_then(|m| m.frame);
        self.greeting.controller = controller;
        self.greeting.formats = formats;
        self.greeting.frame = frame;
    }

    /// Speaks to the machine `id` from now on, whatever the list says later: nothing is ever
    /// sent to another one in its place.
    ///
    /// # Errors
    /// [`ClientError::MachineRemoved`] when the list lacks it; the connection then has no machine.
    pub fn aim(&mut self, id: MachineId) -> Result<(), ClientError> {
        self.takes_only = false;
        self.machine = self.machines.iter().any(|m| m.id == id).then_some(id);
        self.greet_machine();
        self.machine.map(|_| ()).ok_or(ClientError::MachineRemoved)
    }

    /// [`Self::aim`], then the machine's `Status`; its events follow from here on.
    ///
    /// # Errors
    /// As [`Self::aim`] and [`Connection::auth`].
    pub fn pick(&mut self, id: MachineId, deadline: Instant) -> Result<Message, ClientError> {
        self.aim(id)?;
        self.send(&Message::GetStatus)?;
        self.first_status(deadline)
    }

    /// Logs in up to the list of machines, for what concerns the connector or before a
    /// [`Self::pick`]: no machine is taken, not even an only one.
    ///
    /// # Errors
    /// As [`Connection::auth`].
    pub fn log_in(&mut self, token: &Token, deadline: Instant) -> Result<(), ClientError> {
        self.takes_only = false;
        self.send(&Message::Auth {
            token: token.to_hex().to_string(),
            member: None,
        })?;
        self.listed(deadline)
    }

    /// What follows a login: `Authenticated`, `Machines`, then, asked for, the job list and the
    /// status.
    ///
    /// # Errors
    /// As [`Connection::auth`].
    pub(crate) fn logged_in(&mut self, deadline: Instant) -> Result<Message, ClientError> {
        self.listed(deadline)?;
        if self.machines.is_empty() {
            return Ok(Machine::new(Options {
                start_rule: StartRule::Immediate,
            })
            .status());
        }
        self.send(&Message::GetStatus)?;
        self.first_status(deadline)
    }

    /// What follows a pairing: as a login, without a status when there are several machines, for
    /// nobody picked one yet.
    ///
    /// # Errors
    /// As [`Connection::auth`].
    pub(crate) fn paired(&mut self, deadline: Instant) -> Result<(), ClientError> {
        self.listed(deadline)?;
        if self.machine.is_some() {
            self.send(&Message::GetStatus)?;
            self.first_status(deadline)?;
        }
        Ok(())
    }

    /// Reads up to the first `Machines`.
    fn listed(&mut self, deadline: Instant) -> Result<(), ClientError> {
        loop {
            match self.recv(deadline)? {
                Frame::Core(Message::Machines { .. }) => return Ok(()),
                other => self.login_frame(other)?,
            }
        }
    }

    /// Reads up to the first `Status`; the job list before it is kept.
    fn first_status(&mut self, deadline: Instant) -> Result<Message, ClientError> {
        loop {
            match self.recv(deadline)? {
                Frame::Core(Message::Machines { .. }) => {}
                Frame::Core(list @ Message::JobList { .. }) => self.job_list = Some(list),
                Frame::Core(status @ Message::Status { .. }) => return Ok(status),
                Frame::Core(Message::Error {
                    code: ErrorCode::UnknownMachine,
                    ..
                }) => return Err(ClientError::MachineRemoved),
                other => self.login_frame(other)?,
            }
        }
    }

    fn login_frame(&mut self, frame: Frame) -> Result<(), ClientError> {
        match frame {
            Frame::Core(Message::Authenticated { client_name, role }) => {
                self.session = Some((client_name, role));
                Ok(())
            }
            Frame::Core(Message::TokenRenewed { token }) => {
                self.renewed = Token::from_hex(token.expose());
                Ok(())
            }
            // An expired token asks for a new pairing, as an unknown one does.
            Frame::Core(Message::Error {
                code: ErrorCode::PairingRequired | ErrorCode::TokenExpired,
                ..
            }) => Err(ClientError::NoLongerPaired),
            Frame::Core(Message::Error {
                code: ErrorCode::Maintenance,
                ..
            }) => Err(ClientError::InMaintenance),
            other => Err(ClientError::Protocol(format!("{other:?}"))),
        }
    }
}

/// Connects to a paired connector and logs in, up to its list of machines. No machine is taken,
/// not even an only one: the caller picks with [`Connection::pick`], and until then nothing
/// about a machine can be sent.
///
/// # Errors
/// As [`open_paired`](super::open_paired).
pub fn open_listed(
    address: &str,
    default_port: u16,
    spki: SpkiHash,
    token: &Token,
    timeout: Duration,
) -> Result<Connection, ClientError> {
    let deadline = Instant::now() + timeout;
    let mut connection = connect_on(address, default_port, PinMode::Expect(spki), timeout)?;
    connection.log_in(token, deadline)?;
    Ok(connection)
}
