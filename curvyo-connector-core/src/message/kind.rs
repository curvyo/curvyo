//! The name of each message without its content (ADR r7rs, `specs/0177` MM4).

use serde::Deserialize;

use super::Message;

/// One list makes the enum, [`MessageKind::ALL`] and [`Message::kind`]: a message without a row
/// does not compile.
macro_rules! kinds {
    ($($kind:ident),+ $(,)?) => {
        /// The `type` of a message.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
        #[allow(missing_docs)] // each is the message of the same name
        pub enum MessageKind {
            $($kind),+
        }

        impl MessageKind {
            /// Every kind.
            pub const ALL: &[Self] = &[$(Self::$kind),+];
        }

        impl Message {
            /// The message's `type`.
            #[must_use]
            pub const fn kind(&self) -> MessageKind {
                match self {
                    $(Self::$kind { .. } => MessageKind::$kind),+
                }
            }
        }
    };
}

kinds![
    Hello,
    Pair,
    Auth,
    GetStatus,
    ReadSettings,
    ReadPoints,
    SetPoint,
    MovePath,
    FireTest,
    Probe,
    Probed,
    FireEnded,
    WriteSettings,
    LockSettings,
    UnlockSettings,
    GetSettingsLocks,
    ArmJog,
    DisarmJog,
    GetJogArm,
    SubmitChangePlan,
    SubmitJobMap,
    ConfirmChangeRow,
    RetryChange,
    SubmitJob,
    JobChunk,
    Start,
    Pause,
    Resume,
    Stop,
    Unlock,
    Home,
    Jog,
    JogBy,
    JogKeep,
    FrameKeep,
    FrameLoopEnd,
    SetZero,
    JogStop,
    GoToPoint,
    MoveJob,
    RemoveJob,
    RestartFromLine,
    ContinueJob,
    SetJobReference,
    GetMachineConfig,
    SetMachineConfig,
    GetToolTable,
    SetToolTable,
    SetRunNext,
    GetAddons,
    SetOutput,
    Addons,
    GetServiceTasks,
    AddServiceTask,
    EditServiceTask,
    RemoveServiceTask,
    MarkServiceDone,
    ListPorts,
    ApplyConfig,
    GetConfig,
    GetMachines,
    Machines,
    EditConfig,
    IssueCode,
    ListClients,
    RevokeClient,
    GetLog,
    GetLogSince,
    Rotate,
    Enrol,
    CancelEnrol,
    EnrolCode,
    EnrolCheck,
    Enrolled,
    EnrolFailed,
    GetCloud,
    Cloud,
    KeyringEntries,
    Reset,
    Shutdown,
    Welcome,
    Authenticated,
    Ports,
    ConfigApplied,
    Config,
    CodeIssued,
    Clients,
    ClientRevoked,
    LogLines,
    Rotated,
    TokenRenewed,
    ResetDone,
    ShuttingDown,
    Paired,
    SettingsRead,
    PointsRead,
    PointsWritten,
    SettingsWritten,
    SettingsLocks,
    JogArm,
    JobAccepted,
    JobList,
    ServiceTasks,
    MachineConfig,
    ToolTable,
    JobRejected,
    Status,
    Error,
];
