//! Sending a job and the job controls over an authenticated connection; the messages of a job
//! come from `curvyo_connector_core::job_messages`.

use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ErrorCode, JobKind, JobShape, JobTool, MAX_JOB_BYTES, Message, RejectReason, State,
};
use ring::rand::{SecureRandom, SystemRandom};
use uuid::Uuid;

use crate::client::{ClientError, Connection};
use crate::frames::Frame;

/// How long the connector gets to answer a job command.
const COMMAND_WAIT: Duration = Duration::from_millis(600);
/// How long a refusal of `SetOutput` is waited for (it is answered at once, never later).
const SET_OUTPUT_WAIT: Duration = Duration::from_millis(400);
/// How long to look for an immediate rejection after the announcement.
const REJECTION_WAIT: Duration = Duration::from_millis(60);

/// Why a job was not sent.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    /// The connector refused the job.
    #[error("the connector refused the job: {0:?}")]
    Rejected(RejectReason),
    /// The connector refused the job and said why in its own words (`JobRejected.detail`).
    #[error("the connector refused the job: {1}")]
    RejectedSaying(RejectReason, String),
    /// The connection failed.
    #[error(transparent)]
    Client(#[from] ClientError),
}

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

/// A job the connector holds and shows as `Ready`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentJob {
    /// Its id, needed for `Start`.
    pub job_id: Uuid,
    /// Its lines.
    pub lines: u32,
    /// Its size in bytes.
    pub bytes: u64,
    /// Its place among the waiting jobs when the connector listed it behind another job;
    /// `None` when it became the current job.
    pub position: Option<u32>,
}

/// A fresh random job id.
///
/// # Errors
/// [`ClientError::Io`] when the system has no random bytes.
pub fn new_job_id() -> Result<Uuid, ClientError> {
    let mut bytes = [0; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| ClientError::Io("no random bytes are available".to_owned()))?;
    Ok(uuid::Builder::from_random_bytes(bytes).into_uuid())
}

/// The refusal a `JobRejected` for `job_id` makes: with the connector's words when it gave some.
fn rejection(message: &Message, job_id: Uuid) -> Option<SendError> {
    match message {
        Message::JobRejected {
            job_id: id,
            reason,
            detail,
        } if *id == job_id => Some(match detail {
            Some(detail) if !detail.text.is_empty() => {
                SendError::RejectedSaying(*reason, detail.text.clone())
            }
            _ => SendError::Rejected(*reason),
        }),
        _ => None,
    }
}

impl Connection {
    /// Sends `text` as a job called `name`; returns when the connector says `Ready`.
    ///
    /// # Errors
    /// [`SendError::Rejected`] with the connector's reason, or a connection error.
    pub fn send_job(
        &mut self,
        name: &str,
        text: &str,
        deadline: Instant,
    ) -> Result<SentJob, SendError> {
        self.send_job_with_id(new_job_id()?, name, text, deadline)
    }

    /// [`Self::send_job`] with the id chosen by the caller, who follows the job by it
    /// (`specs/0125` B4).
    ///
    /// # Errors
    /// As [`Self::send_job`].
    pub fn send_job_with_id(
        &mut self,
        job_id: Uuid,
        name: &str,
        text: &str,
        deadline: Instant,
    ) -> Result<SentJob, SendError> {
        self.send_kind(job_id, JobKind::Job, name, text, deadline)
    }

    /// [`Self::send_job_with_id`] for a job of `kind`: a frame (`specs/0118` 2b) is sent the same
    /// way and answered with `JobAccepted` once the connector has checked its words. A job takes
    /// the dialect and mode the connector reported for its controller (a file from disk is what
    /// the maker says it is), a frame is G-code for a laser.
    ///
    /// # Errors
    /// As [`Self::send_job`]; a frame with a word it may not hold is `NotAFrame`.
    pub fn send_kind(
        &mut self,
        job_id: Uuid,
        kind: JobKind,
        name: &str,
        text: &str,
        deadline: Instant,
    ) -> Result<SentJob, SendError> {
        let shape = match (kind, self.greeting.controller.as_ref()) {
            (JobKind::Job, Some(info)) => JobShape {
                kind,
                dialect: info.dialect,
                mode: info.mode,
            },
            _ => JobShape::laser(kind),
        };
        self.send_shaped(job_id, shape, name, text, deadline)
    }

    /// [`Self::send_kind`] with the job's own dialect and mode, as the page that built it says
    /// (`specs/0159` criteria 94 to 96): the connector refuses a job its controller does not speak.
    ///
    /// # Errors
    /// As [`Self::send_job`]; `DialectMismatch` or `ModeMismatch` for a job of another dialect
    /// or mode.
    pub fn send_shaped(
        &mut self,
        job_id: Uuid,
        shape: JobShape,
        name: &str,
        text: &str,
        deadline: Instant,
    ) -> Result<SentJob, SendError> {
        self.send_measured(job_id, (shape, None, &[]), name, text, deadline)
    }

    /// [`Self::send_shaped`] with a plotter job's step in µm, which the connector's cut meter
    /// needs and cannot read from the text (`specs/zxzg-machine-maintenance` MM14), and a
    /// canonical job's tool table (`specs/bkdk` S1b-C20).
    ///
    /// # Errors
    /// As [`Self::send_shaped`].
    pub fn send_measured(
        &mut self,
        job_id: Uuid,
        (shape, step_um, tools): (JobShape, Option<u32>, &[JobTool]),
        name: &str,
        text: &str,
        deadline: Instant,
    ) -> Result<SentJob, SendError> {
        let (submit, parts) =
            curvyo_connector_core::job_messages(job_id, shape, step_um, tools, name, text);
        let bytes = text.len() as u64;
        self.send(&submit)?;
        if let Some(refusal) = self.early_rejection(job_id)? {
            return Err(refusal);
        }
        for part in &parts {
            self.send(part)?;
        }
        loop {
            let message = self.recv_message(deadline)?;
            if let Some(refusal) = rejection(&message, job_id) {
                return Err(refusal);
            }
            if let Message::JobAccepted {
                job_id: accepted,
                position,
                ..
            } = message
                && accepted == job_id
            {
                let lines = shape.dialect.command_count(text);
                return Ok(SentJob {
                    job_id,
                    lines,
                    bytes,
                    position,
                });
            }
        }
    }

    /// Sends the text of a job file picked from disk (`specs/bkdk` S1b-C30, S1b-C31): a file whose
    /// first line that is not blank and not `%` begins with `(curvyo canonical` goes as the format
    /// `rs274ngc`, translated by the connector, and any other file as it is today. A canonical
    /// file the connector cannot read is refused here, in the app's words, with nothing sent and
    /// never as `gcode`.
    ///
    /// # Errors
    /// [`SendError::RejectedSaying`] with `NotCanonical` for that refusal; otherwise as
    /// [`Self::send_job`].
    pub fn send_file_text(
        &mut self,
        name: &str,
        text: &str,
        deadline: Instant,
    ) -> Result<SentJob, SendError> {
        let Some(lead) = curvyo_connector_core::canonical_lead(text) else {
            return self.send_job(name, text, deadline);
        };
        if let Some(words) =
            curvyo_connector_core::canonical_refusal(lead, self.greeting.formats.as_ref())
        {
            return Err(SendError::RejectedSaying(RejectReason::NotCanonical, words));
        }
        let shape = JobShape {
            kind: JobKind::Job,
            dialect: curvyo_connector_core::Dialect::Rs274ngc,
            mode: None,
        };
        self.send_shaped(new_job_id()?, shape, name, text, deadline)
    }

    /// Announces a job of `size` bytes that is not sent (a file above the limit): the connector
    /// refuses it and logs the refusal.
    ///
    /// # Errors
    /// [`SendError::Rejected`], normally with `TooLarge`.
    pub fn announce_oversized(
        &mut self,
        name: &str,
        size: u64,
        deadline: Instant,
    ) -> Result<(), SendError> {
        debug_assert!(size > MAX_JOB_BYTES);
        let job_id = new_job_id()?;
        self.send(&Message::SubmitJob {
            job_id,
            name: name.to_owned(),
            kind: JobKind::Job,
            dialect: curvyo_connector_core::Dialect::Gcode,
            mode: Some(curvyo_connector_core::JobMode::Laser),
            bytes: size,
            sha256: String::new(),
            step_um: None,
            tools: Vec::new(),
        })?;
        loop {
            let message = self.recv_message(deadline)?;
            if let Some(refusal) = rejection(&message, job_id) {
                return Err(refusal);
            }
        }
    }

    fn early_rejection(&mut self, job_id: Uuid) -> Result<Option<SendError>, ClientError> {
        let until = Instant::now() + REJECTION_WAIT;
        while let Some(frame) = self.try_recv(until)? {
            if let Frame::Core(message) = frame
                && let Some(refusal) = rejection(&message, job_id)
            {
                return Ok(Some(refusal));
            }
        }
        Ok(None)
    }

    /// Sends one maintenance call (`AddServiceTask`, `EditServiceTask`, `RemoveServiceTask`,
    /// `MarkServiceDone`) and waits for the tasks as they are afterwards.
    ///
    /// # Errors
    /// [`ClientError::Protocol`] with the connector's error code in words (`OwnerRequired`,
    /// `UnknownTask`, `UnknownType` from a connector that predates maintenance);
    /// [`ClientError::TimedOut`] when nothing answers.
    pub fn service_call(&mut self, message: &Message) -> Result<Message, ClientError> {
        self.send(message)?;
        let until = Instant::now() + COMMAND_WAIT;
        while let Some(frame) = self.try_recv(until)? {
            match frame {
                Frame::Core(Message::Error { code, .. }) => {
                    return Err(ClientError::Protocol(format!("{code:?}")));
                }
                Frame::Core(tasks @ Message::ServiceTasks { .. }) => return Ok(tasks),
                _ => {}
            }
        }
        Err(ClientError::TimedOut)
    }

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

    /// Switches the hook output `output` to `value` (`SetOutput`, `specs/bkdk` S2-C12). The
    /// connector answers nothing on success (the switched value follows in `Addons`); a refusal is
    /// its `Error`. `Ok(None)` when none came within the short wait.
    ///
    /// # Errors
    /// [`ClientError::Protocol`] only when the link fails.
    pub fn set_output_call(
        &mut self,
        output: u16,
        value: u8,
    ) -> Result<Option<(ErrorCode, String)>, ClientError> {
        self.send(&Message::SetOutput { output, value })?;
        let until = Instant::now() + SET_OUTPUT_WAIT;
        loop {
            match self.try_recv(until) {
                Ok(Some(Frame::Core(Message::Error { code, message }))) => {
                    return Ok(Some((code, message)));
                }
                Ok(Some(_)) => {}
                Ok(None) => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }

    /// Sends one job command (`Start`, `Pause`, `Resume`, `Stop`) and waits briefly for what it
    /// changed: the new `Status`, the unchanged one when nothing changed (`Stop` is idempotent),
    /// or the connector's `Error`.
    ///
    /// # Errors
    /// [`ClientError::Protocol`] with the connector's error code in words.
    pub fn command(
        &mut self,
        message: &Message,
        before: State,
    ) -> Result<Option<Message>, ClientError> {
        self.send(message)?;
        let until = Instant::now() + COMMAND_WAIT;
        while let Some(frame) = self.try_recv(until)? {
            match frame {
                Frame::Core(Message::Error { code, message }) => {
                    return Err(refusal(code, message));
                }
                Frame::Core(status @ Message::Status { state, .. }) if state != before => {
                    return Ok(Some(status));
                }
                _ => {}
            }
        }
        Ok(None)
    }
}

/// The sentence the job machine gives a `WrongState` that names no cause.
const GENERIC_WRONG_STATE: &str = "This does not fit the current state.";

/// The error of a refused command: the code's name, or the connector's own words for a
/// `WrongState` that names its cause (`specs/bkdk` S1-C42, "`LinuxCNC` is off").
fn refusal(code: ErrorCode, message: String) -> ClientError {
    if code == ErrorCode::WrongState && message != GENERIC_WRONG_STATE && !message.is_empty() {
        ClientError::Said { text: message }
    } else {
        ClientError::Protocol(format!("{code:?}"))
    }
}

/// Whether the error code names a command that does not fit the state.
#[must_use]
pub fn is_wrong_state(error: &ClientError) -> bool {
    match error {
        ClientError::Protocol(text) => text == &format!("{:?}", ErrorCode::WrongState),
        ClientError::Said { .. } => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_connector_core::RejectDetail;

    fn rejected(detail: Option<RejectDetail>) -> Message {
        Message::JobRejected {
            job_id: Uuid::nil(),
            reason: RejectReason::ModeMismatch,
            detail,
        }
    }

    /// `specs/bkdk` S1-C28: the connector's words reach the sender, not only the reason's name.
    #[test]
    fn a_rejection_with_words_keeps_the_words() {
        let detail = RejectDetail {
            line: 0,
            word: String::new(),
            text: "LinuxCNC takes spindle jobs only for now".to_owned(),
        };
        assert_eq!(
            rejection(&rejected(Some(detail)), Uuid::nil()),
            Some(SendError::RejectedSaying(
                RejectReason::ModeMismatch,
                "LinuxCNC takes spindle jobs only for now".to_owned()
            ))
        );
    }

    #[test]
    fn a_rejection_without_words_is_the_reasons_name_only() {
        assert_eq!(
            rejection(&rejected(None), Uuid::nil()),
            Some(SendError::Rejected(RejectReason::ModeMismatch))
        );
    }

    /// `specs/bkdk` S1-C42: a refused command's own words are passed on, the generic sentence is not.
    #[test]
    fn a_wrong_state_with_its_own_words_says_them() {
        assert_eq!(
            refusal(ErrorCode::WrongState, "LinuxCNC is off".to_owned()),
            ClientError::Said {
                text: "LinuxCNC is off".to_owned()
            }
        );
        assert_eq!(
            refusal(ErrorCode::WrongState, GENERIC_WRONG_STATE.to_owned()),
            ClientError::Protocol("WrongState".to_owned())
        );
    }
}
