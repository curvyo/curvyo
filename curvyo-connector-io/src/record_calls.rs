//! The record calls (machine config, tool table) over an authenticated connection.

use std::time::{Duration, Instant};

use curvyo_connector_core::{ErrorCode, Message};

use crate::client::{ClientError, Connection};
use crate::frames::Frame;

/// How long the connector gets to answer a record call.
const COMMAND_WAIT: Duration = Duration::from_millis(600);

/// What a stored or refused `SetMachineConfig` or `SetToolTable` came back as.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigWrite {
    /// Stored: the `MachineConfig` (or `ToolTable`) the connector holds now.
    Stored(Message),
    /// A rule broke (`InvalidConfig`): the connector's words, led by the field's path.
    Invalid(String),
    /// The `base` was stale (`ConfigChanged`): the current record's message, when it followed.
    Changed(Option<Message>),
    /// Any other refusal, by its code (`OwnerRequired`; `UnknownType` from a connector that
    /// predates the config).
    Refused(ErrorCode),
}

impl Connection {
    /// Stores a machine config (`SetMachineConfig`, an owner's) on this connection and reads the
    /// connector's answer: the stored `MachineConfig`, the refusal of a rule with its words, or a
    /// stale `base` with the current `MachineConfig` that follows it
    /// (`specs/bkdk-canonical-machine-interface` S1b-C2, S1b-C4, S1b-C5).
    ///
    /// # Errors
    /// [`ClientError::TimedOut`] when nothing answers; every refusal is a [`ConfigWrite`].
    pub fn machine_config_call(
        &mut self,
        config: serde_json::Value,
        base: Option<String>,
    ) -> Result<ConfigWrite, ClientError> {
        self.write_call(&Message::SetMachineConfig { config, base }, |m| {
            matches!(m, Message::MachineConfig { .. })
        })
    }

    /// Stores the machine's tool table (`SetToolTable`, an owner's) on this connection and reads
    /// the answer as [`Self::machine_config_call`] does: the stored `ToolTable`, the refusal of a
    /// rule with its words, or a stale `base` with the current `ToolTable` that follows it
    /// (`specs/cac8` slice 4, C22, C23). `UnknownType` comes back as a refusal: the connector
    /// predates the table.
    ///
    /// # Errors
    /// [`ClientError::TimedOut`] when nothing answers; every refusal is a [`ConfigWrite`].
    pub fn tool_table_call(
        &mut self,
        table: serde_json::Value,
        base: Option<String>,
    ) -> Result<ConfigWrite, ClientError> {
        self.write_call(&Message::SetToolTable { table, base }, |m| {
            matches!(m, Message::ToolTable { .. })
        })
    }

    /// Asks for the tool table (`GetToolTable`; any paired client) and returns the `ToolTable`
    /// the connector answers, or its refusal by code (`UnknownType` from a connector that
    /// predates the table).
    ///
    /// # Errors
    /// [`ClientError::TimedOut`] when nothing answers.
    pub fn tool_table_get(&mut self) -> Result<Result<Message, ErrorCode>, ClientError> {
        self.send(&Message::GetToolTable)?;
        let until = Instant::now() + COMMAND_WAIT;
        loop {
            match self.try_recv(until)? {
                Some(Frame::Core(Message::Error { code, .. })) => return Ok(Err(code)),
                Some(Frame::Core(table @ Message::ToolTable { .. })) => return Ok(Ok(table)),
                Some(_) => {}
                None => return Err(ClientError::TimedOut),
            }
        }
    }

    /// Sends `set` and reads what a record store answers: `stored` marks the record's message
    /// (config or table), which is the stored one, or the current one after a stale `base`.
    fn write_call(
        &mut self,
        set: &Message,
        stored: fn(&Message) -> bool,
    ) -> Result<ConfigWrite, ClientError> {
        self.send(set)?;
        let until = Instant::now() + COMMAND_WAIT;
        let mut changed = false;
        loop {
            let frame = match self.try_recv(until) {
                Ok(Some(frame)) => frame,
                Ok(None) if changed => return Ok(ConfigWrite::Changed(None)),
                Ok(None) => return Err(ClientError::TimedOut),
                Err(e) => return Err(e),
            };
            match frame {
                Frame::Core(Message::Error {
                    code: ErrorCode::ConfigChanged,
                    ..
                }) => changed = true,
                Frame::Core(Message::Error {
                    code: ErrorCode::InvalidConfig,
                    message,
                }) => return Ok(ConfigWrite::Invalid(message)),
                Frame::Core(Message::Error { code, .. }) => {
                    return Ok(ConfigWrite::Refused(code));
                }
                Frame::Core(current) if stored(&current) => {
                    return Ok(if changed {
                        ConfigWrite::Changed(Some(current))
                    } else {
                        ConfigWrite::Stored(current)
                    });
                }
                _ => {}
            }
        }
    }
}
