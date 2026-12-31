//! Decides whether a peer may send a message in a mode (architect addendum D4): one pure table
//! for the LAN and, later, the relay.

use crate::admin::Role;
use crate::message::{ErrorCode, Message};

/// The connector's mode as the table needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Not configured; `window_open` while `ApplyConfig` is still taken.
    Maintenance {
        /// Whether the setup window is open.
        window_open: bool,
    },
    /// Configured from `connector.toml`.
    Configured,
    /// Run with the command-line flags of slices 2 and 4: no owners.
    Foreground,
}

/// What a message is, for the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Hello,
    ListPorts,
    ApplyConfig,
    Login,
    Job,
    /// `Jog`, `JogKeep`, `GoToPoint`, `SetZero`: moving the head by hand, and the work zero, are
    /// an owner's (Frage 308 A, 380 A; `specs/0161` 97, Proposal).
    Motion,
    /// `MoveJob`, `RemoveJob`, `SetRunNext`: the job list.
    List,
    /// `MoveJob`, `RestartFromLine`, `ContinueJob`, `AddServiceTask`, `EditServiceTask`, `RemoveServiceTask`, `SetMachineConfig`, `SetToolTable`, `SetOutput`: only an
    /// owner reorders, restarts or changes the maintenance tasks or the machine config or tool table (`GetServiceTasks` and
    /// `MarkServiceDone` are any paired client's).
    OwnerList,
    OwnerCall,
    /// `WriteSettings`, `LockSettings`, `UnlockSettings`: only an owner changes the controller's
    /// settings or their locks (ADR fv64, xw54).
    Setting,
    /// `ArmJog`, `DisarmJog`, `GetJogArm`: only an owner arms the connector's input hook or asks
    /// about it (ADR 2sak; the rule of who arms from where is `arm_change`).
    Arm,
}

#[allow(clippy::too_many_lines)] // one flat table, a split would only hide a row
fn kind(message: &Message) -> Kind {
    match message {
        Message::Hello { .. } => Kind::Hello,
        Message::ListPorts => Kind::ListPorts,
        Message::ApplyConfig { .. } => Kind::ApplyConfig,
        Message::Pair { .. } | Message::Auth { .. } => Kind::Login,
        Message::Jog { .. }
        | Message::JogBy { .. }
        | Message::MovePath { .. }
        | Message::FireTest { .. }
        | Message::Probe { .. }
        | Message::JogKeep
        | Message::GoToPoint { .. }
        | Message::ConfirmChangeRow { .. }
        | Message::RetryChange
        | Message::SetZero { .. } => Kind::Motion,
        Message::WriteSettings { .. }
        | Message::ReadPoints
        | Message::SetPoint { .. }
        | Message::LockSettings { .. }
        | Message::UnlockSettings { .. } => Kind::Setting,
        Message::ArmJog | Message::DisarmJog | Message::GetJogArm => Kind::Arm,
        Message::MoveJob { .. }
        | Message::RestartFromLine { .. }
        | Message::ContinueJob { .. }
        | Message::SetJobReference { .. }
        | Message::AddServiceTask { .. }
        | Message::EditServiceTask { .. }
        | Message::RemoveServiceTask { .. }
        | Message::SetMachineConfig { .. }
        | Message::SetToolTable { .. }
        | Message::SetOutput { .. } => Kind::OwnerList,
        Message::RemoveJob { .. } | Message::SetRunNext { .. } => Kind::List,
        Message::GetConfig
        | Message::IssueCode { .. }
        | Message::ListClients
        | Message::RevokeClient { .. }
        | Message::GetLog { .. }
        | Message::GetLogSince { .. }
        | Message::Rotate
        | Message::EditConfig { .. }
        | Message::Enrol { .. }
        | Message::CancelEnrol
        | Message::Reset { .. }
        | Message::Shutdown { .. } => Kind::OwnerCall,
        // The job and control messages, `GetStatus`, `ReadSettings`, `Unlock`, `Home` (a member's
        // waits for an owner, `specs/0118` 37), `JogStop`, the task reads and Mark done; and the
        // answers only a connector sends (the job machine refuses those as unexpected).
        Message::GetStatus
        | Message::GetMachines
        | Message::Machines { .. }
        | Message::GetCloud
        | Message::KeyringEntries { .. }
        | Message::EnrolCode { .. }
        | Message::EnrolCheck { .. }
        | Message::Enrolled { .. }
        | Message::EnrolFailed { .. }
        | Message::Cloud { .. }
        | Message::ReadSettings
        | Message::GetSettingsLocks
        | Message::SettingsLocks { .. }
        | Message::FireEnded { .. }
        | Message::Probed { .. }
        | Message::JogArm { .. }
        | Message::SubmitJob { .. }
        | Message::FrameKeep { .. }
        | Message::FrameLoopEnd { .. }
        | Message::SubmitChangePlan { .. }
        | Message::SubmitJobMap { .. }
        | Message::JobChunk { .. }
        | Message::Start { .. }
        | Message::Pause
        | Message::Resume { .. }
        | Message::Stop
        | Message::Unlock
        | Message::Home
        | Message::JogStop
        | Message::GetServiceTasks { .. }
        | Message::GetMachineConfig
        | Message::MachineConfig { .. }
        | Message::GetToolTable
        | Message::ToolTable { .. }
        | Message::GetAddons
        | Message::Addons { .. }
        | Message::MarkServiceDone { .. }
        | Message::Welcome { .. }
        | Message::Authenticated { .. }
        | Message::Ports { .. }
        | Message::ConfigApplied { .. }
        | Message::Config { .. }
        | Message::CodeIssued { .. }
        | Message::Clients { .. }
        | Message::ClientRevoked { .. }
        | Message::LogLines { .. }
        | Message::Rotated { .. }
        | Message::TokenRenewed { .. }
        | Message::ResetDone
        | Message::ShuttingDown
        | Message::Paired { .. }
        | Message::SettingsRead { .. }
        | Message::SettingsWritten { .. }
        | Message::PointsRead { .. }
        | Message::PointsWritten { .. }
        | Message::JobAccepted { .. }
        | Message::JobList { .. }
        | Message::ServiceTasks { .. }
        | Message::JobRejected { .. }
        | Message::Status { .. }
        | Message::Error { .. } => Kind::Job,
    }
}

/// Whether `peer` (`None`: not logged in) may send `message` in `mode`; the refusal's code when
/// not. `Pair` and `Auth` pass outside maintenance mode: the session's login rules decide them.
/// A member's `Home` passes: the job machine holds it until an owner confirms (`specs/0118` 37);
/// a member's `Jog`, `JogKeep` and `GoToPoint` are refused, `JogStop` passes.
///
/// # Errors
/// The `ErrorCode` of the refusal.
pub fn admit(mode: Mode, peer: Option<Role>, message: &Message) -> Result<(), ErrorCode> {
    let kind = kind(message);
    if kind == Kind::Hello {
        return Ok(());
    }
    match mode {
        Mode::Maintenance { window_open } => match kind {
            Kind::ListPorts => Ok(()),
            Kind::ApplyConfig if window_open => Ok(()),
            Kind::ApplyConfig => Err(ErrorCode::MaintenanceClosed),
            _ => Err(ErrorCode::Maintenance),
        },
        Mode::Configured => match (kind, peer) {
            (Kind::Login, _) | (_, Some(Role::Owner)) => Ok(()),
            (Kind::ListPorts | Kind::ApplyConfig, _)
            | (
                Kind::OwnerCall | Kind::Motion | Kind::OwnerList | Kind::Setting | Kind::Arm,
                Some(Role::Member),
            ) => Err(ErrorCode::OwnerRequired),
            (_, None) => Err(ErrorCode::PairingRequired),
            (_, Some(Role::Member)) => Ok(()),
        },
        Mode::Foreground => match (kind, peer) {
            (Kind::Login, _) => Ok(()),
            (Kind::ListPorts | Kind::ApplyConfig, _) | (Kind::OwnerCall, Some(_)) => {
                Err(ErrorCode::OwnerRequired)
            }
            (_, None) => Err(ErrorCode::PairingRequired),
            (_, Some(_)) => Ok(()),
        },
    }
}

/// The `Error` the connector answers a refusal of [`admit`] with, in fixed words.
#[must_use]
pub fn refusal(code: ErrorCode) -> Message {
    let message = match code {
        ErrorCode::Maintenance => "The connector is in maintenance mode.",
        ErrorCode::MaintenanceClosed => "The setup window is closed.",
        ErrorCode::OwnerRequired => "Only an owner may send this.",
        ErrorCode::PairingRequired => "Pair or authenticate first.",
        ErrorCode::NoMachine => "No machine on this connector.",
        ErrorCode::MachineNotNamed => "Name a machine.",
        ErrorCode::UnknownMachine => "Unknown machine.",
        _ => "The connector does not accept this message.",
    };
    Message::Error {
        code,
        message: message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::admin::{LogName, Role};
    use crate::config::{ConnectorConfig, ControllerConfig};
    use crate::jog::{JogAxis, JogDirection, JogStep};

    fn config() -> ConnectorConfig {
        ConnectorConfig {
            machines: vec![crate::config::ConnectorMachine {
                id: None,
                name: "a".into(),
                require_home: false,
                fixed: false,
                controller: ControllerConfig::Fake {
                    lines_per_second: 20,
                    alarm_at_line: None,
                    spindle: false,
                },
                addons: Vec::new(),
                locks: std::collections::BTreeMap::new(),
                inputs: Vec::new(),
            }],
            format: 1,
            name: "a".into(),
            owner: None,
            listen: None,
            log_level: crate::config::LogLevel::Info,
            advertise: true,
        }
    }

    /// One message of each row of the D4 table, with its row name.
    #[allow(clippy::too_many_lines)] // one flat table, a split would only hide a row
    fn rows() -> Vec<(&'static str, Message)> {
        let id = uuid::Uuid::nil();
        vec![
            (
                "Hello",
                Message::Hello {
                    protocol: 0,
                    software: "x".into(),
                    version: "0".into(),
                    client_name: None,
                    keyring_heads: Vec::new(),
                },
            ),
            ("ListPorts", Message::ListPorts),
            (
                "ApplyConfig",
                Message::ApplyConfig {
                    config: config(),
                    client_name: "c".into(),
                },
            ),
            (
                "Pair",
                Message::Pair {
                    code: "x".into(),
                    client_name: "c".into(),
                },
            ),
            (
                "Auth",
                Message::Auth {
                    token: "x".into(),
                    member: None,
                },
            ),
            ("GetStatus", Message::GetStatus),
            ("Start", Message::Start { job_id: id }),
            ("Pause", Message::Pause),
            ("Resume", Message::Resume { skip_addons: false }),
            ("Stop", Message::Stop),
            ("Unlock", Message::Unlock),
            ("Home", Message::Home),
            (
                "Jog",
                Message::Jog {
                    axis: JogAxis::X,
                    direction: JogDirection::Plus,
                    step: JogStep::One,
                    hold: false,
                },
            ),
            (
                "JogBy",
                Message::JogBy {
                    axis: JogAxis::X,
                    direction: JogDirection::Plus,
                    distance: crate::millimetres::Millimetres(2.5),
                    feed: crate::jog::Feed(600.0),
                    hold: false,
                },
            ),
            ("JogKeep", Message::JogKeep),
            ("JogStop", Message::JogStop),
            ("FrameKeep", Message::FrameKeep { job_id: id }),
            ("FrameLoopEnd", Message::FrameLoopEnd { job_id: id }),
            (
                "SetZero",
                Message::SetZero {
                    axes: crate::jog::ZeroAxes::Z,
                },
            ),
            (
                "GoToPoint",
                Message::GoToPoint {
                    x: crate::Millimetres(1.0),
                    y: crate::Millimetres(2.0),
                    pulse: None,
                },
            ),
            (
                "MoveJob",
                Message::MoveJob {
                    job_id: id,
                    from: 1,
                    to: 2,
                },
            ),
            ("RemoveJob", Message::RemoveJob { job_id: id }),
            (
                "RestartFromLine",
                Message::RestartFromLine {
                    job_id: id,
                    line: 12,
                },
            ),
            (
                "ContinueJob",
                Message::ContinueJob {
                    job_id: id,
                    line: 12,
                    workpiece: None,
                    references: Vec::new(),
                    tool: None,
                },
            ),
            (
                "SetJobReference",
                Message::SetJobReference {
                    job_id: id,
                    index: 1,
                },
            ),
            (
                "SetRunNext",
                Message::SetRunNext {
                    job_id: id,
                    on: true,
                },
            ),
            (
                "LockSettings",
                Message::LockSettings {
                    keys: Vec::new(),
                    all: true,
                },
            ),
            (
                "UnlockSettings",
                Message::UnlockSettings {
                    keys: Vec::new(),
                    all: true,
                },
            ),
            ("GetSettingsLocks", Message::GetSettingsLocks),
            ("GetConfig", Message::GetConfig),
            (
                "IssueCode",
                Message::IssueCode {
                    client_name: "c".into(),
                    role: Role::Member,
                },
            ),
            (
                "SetOutput",
                Message::SetOutput {
                    output: 2,
                    value: 100,
                },
            ),
            ("ListClients", Message::ListClients),
            ("RevokeClient", Message::RevokeClient { name: "c".into() }),
            (
                "GetLog",
                Message::GetLog {
                    log: LogName::Jobs,
                    last: 1,
                },
            ),
            (
                "Reset",
                Message::Reset {
                    connector_name: "a".into(),
                },
            ),
            (
                "Shutdown",
                Message::Shutdown {
                    stop_running: false,
                },
            ),
        ]
    }

    fn cell(result: Result<(), ErrorCode>) -> String {
        match result {
            Ok(()) => "yes".to_owned(),
            Err(code) => format!("{code:?}"),
        }
    }

    /// The whole table of addendum D4, one line per message: maintenance open, maintenance
    /// closed, configured not logged in, member, owner, foreground not logged in, foreground paired.
    #[test]
    fn the_whole_table() {
        let open = Mode::Maintenance { window_open: true };
        let closed = Mode::Maintenance { window_open: false };
        let columns = [
            (open, None),
            (closed, None),
            (Mode::Configured, None),
            (Mode::Configured, Some(Role::Member)),
            (Mode::Configured, Some(Role::Owner)),
            (Mode::Foreground, None),
            (Mode::Foreground, Some(Role::Member)),
        ];
        let table: Vec<String> = rows()
            .iter()
            .map(|(name, message)| {
                let cells: Vec<String> = columns
                    .iter()
                    .map(|(mode, peer)| cell(admit(*mode, *peer, message)))
                    .collect();
                format!("{name}: {}", cells.join(" "))
            })
            .collect();
        let expected = [
            "Hello: yes yes yes yes yes yes yes",
            "ListPorts: yes yes OwnerRequired OwnerRequired yes OwnerRequired OwnerRequired",
            "ApplyConfig: yes MaintenanceClosed OwnerRequired OwnerRequired yes OwnerRequired OwnerRequired",
            "Pair: Maintenance Maintenance yes yes yes yes yes",
            "Auth: Maintenance Maintenance yes yes yes yes yes",
            "GetStatus: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "Start: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "Pause: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "Resume: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "Stop: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "Unlock: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "Home: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "Jog: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "JogBy: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "JogKeep: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "JogStop: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "FrameKeep: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "FrameLoopEnd: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "SetZero: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "GoToPoint: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "MoveJob: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "RemoveJob: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "RestartFromLine: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "ContinueJob: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "SetJobReference: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "SetRunNext: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "LockSettings: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "UnlockSettings: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "GetSettingsLocks: Maintenance Maintenance PairingRequired yes yes PairingRequired yes",
            "GetConfig: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired OwnerRequired",
            "IssueCode: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired OwnerRequired",
            "SetOutput: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired yes",
            "ListClients: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired OwnerRequired",
            "RevokeClient: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired OwnerRequired",
            "GetLog: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired OwnerRequired",
            "Reset: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired OwnerRequired",
            "Shutdown: Maintenance Maintenance PairingRequired OwnerRequired yes PairingRequired OwnerRequired",
        ];
        assert_eq!(table, expected);
    }
}
