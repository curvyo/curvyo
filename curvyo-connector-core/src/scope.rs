//! Says for every message whether it belongs to one machine or to the connector (ADR r7rs,
//! `specs/0177` criterion 6).

use crate::admin::LogName;
use crate::machine_id::MachineId;
use crate::message::{ErrorCode, Message};

/// Whom a message is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// One machine: the envelope names it.
    Machine,
    /// The connector (the computer): the envelope names none.
    Connector,
    /// An `Error`: the machine of the request it answers, none for a connector request.
    Answer,
}

/// The scope of `message`. The log messages follow the log they name.
#[must_use]
#[allow(clippy::too_many_lines)] // one flat table, a split would only hide a row
pub fn scope(message: &Message) -> Scope {
    match message {
        Message::Error { .. } => Scope::Answer,
        Message::GetStatus
        | Message::ReadSettings
        | Message::SettingsRead { .. }
        | Message::WriteSettings { .. }
        | Message::SettingsWritten { .. }
        | Message::LockSettings { .. }
        | Message::UnlockSettings { .. }
        | Message::GetSettingsLocks
        | Message::SettingsLocks { .. }
        | Message::ReadPoints
        | Message::SetPoint { .. }
        | Message::PointsRead { .. }
        | Message::PointsWritten { .. }
        | Message::MovePath { .. }
        | Message::FireTest { .. }
        | Message::FireEnded { .. }
        | Message::Probe { .. }
        | Message::Probed { .. }
        | Message::ArmJog
        | Message::DisarmJog
        | Message::GetJogArm
        | Message::JogArm { .. }
        | Message::SubmitChangePlan { .. }
        | Message::SubmitJobMap { .. }
        | Message::ConfirmChangeRow { .. }
        | Message::RetryChange
        | Message::SubmitJob { .. }
        | Message::JobChunk { .. }
        | Message::Start { .. }
        | Message::Pause
        | Message::Resume { .. }
        | Message::Stop
        | Message::Unlock
        | Message::Home
        | Message::Jog { .. }
        | Message::JogBy { .. }
        | Message::JogKeep
        | Message::FrameKeep { .. }
        | Message::FrameLoopEnd { .. }
        | Message::SetZero { .. }
        | Message::JogStop
        | Message::GoToPoint { .. }
        | Message::MoveJob { .. }
        | Message::RemoveJob { .. }
        | Message::RestartFromLine { .. }
        | Message::ContinueJob { .. }
        | Message::SetJobReference { .. }
        | Message::GetMachineConfig
        | Message::SetMachineConfig { .. }
        | Message::MachineConfig { .. }
        | Message::GetToolTable
        | Message::SetToolTable { .. }
        | Message::ToolTable { .. }
        | Message::SetRunNext { .. }
        | Message::GetAddons
        | Message::Addons { .. }
        | Message::SetOutput { .. }
        | Message::GetServiceTasks { .. }
        | Message::AddServiceTask { .. }
        | Message::EditServiceTask { .. }
        | Message::RemoveServiceTask { .. }
        | Message::MarkServiceDone { .. }
        | Message::ServiceTasks { .. }
        | Message::JobAccepted { .. }
        | Message::JobList { .. }
        | Message::JobRejected { .. }
        | Message::Status { .. } => Scope::Machine,
        Message::GetLog { log, .. }
        | Message::GetLogSince { log, .. }
        | Message::LogLines { log, .. } => match log {
            LogName::Jobs => Scope::Machine,
            LogName::Admin => Scope::Connector,
        },
        Message::Hello { .. }
        | Message::Pair { .. }
        | Message::Auth { .. }
        | Message::ListPorts
        | Message::ApplyConfig { .. }
        | Message::EditConfig { .. }
        | Message::GetConfig
        | Message::GetMachines
        | Message::Machines { .. }
        | Message::IssueCode { .. }
        | Message::ListClients
        | Message::RevokeClient { .. }
        | Message::Rotate
        | Message::Enrol { .. }
        | Message::CancelEnrol
        | Message::EnrolCode { .. }
        | Message::EnrolCheck { .. }
        | Message::Enrolled { .. }
        | Message::EnrolFailed { .. }
        | Message::GetCloud
        | Message::Cloud { .. }
        | Message::KeyringEntries { .. }
        | Message::Reset { .. }
        | Message::Shutdown { .. }
        | Message::Welcome { .. }
        | Message::Authenticated { .. }
        | Message::Ports { .. }
        | Message::ConfigApplied { .. }
        | Message::Config { .. }
        | Message::CodeIssued { .. }
        | Message::Clients { .. }
        | Message::ClientRevoked { .. }
        | Message::Rotated { .. }
        | Message::TokenRenewed { .. }
        | Message::ResetDone
        | Message::ShuttingDown
        | Message::Paired { .. } => Scope::Connector,
    }
}

/// The machine a request about one machine means, of the connector's `machines`: the named one,
/// else the only one.
///
/// # Errors
/// `NoMachine`, `MachineNotNamed` or `UnknownMachine` (`specs/0177` criteria 4 and 5).
pub fn resolve_machine(
    requested: Option<MachineId>,
    machines: &[MachineId],
) -> Result<MachineId, ErrorCode> {
    match (requested, machines) {
        (_, []) => Err(ErrorCode::NoMachine),
        (Some(id), _) if machines.contains(&id) => Ok(id),
        (Some(_), _) => Err(ErrorCode::UnknownMachine),
        (None, [only]) => Ok(*only),
        (None, _) => Err(ErrorCode::MachineNotNamed),
    }
}
