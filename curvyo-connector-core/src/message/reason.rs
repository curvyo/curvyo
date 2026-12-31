//! The wire types of a refusal or a settings write: the reason, whatever the request.

use serde::{Deserialize, Serialize};

/// Why settings are written when the table is not the reason (additive, `specs/3q0n` S11-C8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WriteReason {
    /// The maker's own measurement of an axis (slice 11).
    Calibration,
    /// The same, with the length the maker measured in micrometres (slice 14, S14-C4): the one
    /// `admin.log` line names the kind and the measured value.
    CalibrationMeasured {
        /// The measured length, micrometres.
        measured_um: u64,
    },
}

impl WriteReason {
    /// A calibration whose measured length is `mm` (rounded to a micrometre).
    #[must_use]
    pub fn calibration_of(mm: f64) -> Self {
        if mm.is_finite() && mm > 0.0 && mm < 1.0e9 {
            // invariant: positive, finite and below 1e12 micrometres, so the cast is exact enough.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let measured_um = (mm * 1000.0).round() as u64;
            if measured_um == 0 {
                return Self::Calibration;
            }
            Self::CalibrationMeasured { measured_um }
        } else {
            Self::Calibration
        }
    }

    /// The words `admin.log` carries: "calibration" or "calibration, measured 98.600 mm".
    #[must_use]
    pub fn word(self) -> String {
        match self {
            Self::Calibration => "calibration".to_owned(),
            Self::CalibrationMeasured { measured_um } => format!(
                "calibration, measured {}.{:03} mm",
                measured_um / 1000,
                measured_um % 1000
            ),
        }
    }
}

/// Why a submitted job is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    /// A job is already held.
    Busy,
    /// The announced or sent size is above a limit.
    TooLarge,
    /// The text does not hash to the announced value, or the chunks are out of order.
    HashMismatch,
    /// The text has a byte outside printable ASCII and newline.
    NotAscii,
    /// No controller is attached.
    NoController,
    /// The controller's laser mode is off (GRBL `$32=0`, `specs/0127` G34).
    LaserModeOff,
    /// The controller's laser mode could not be read (GRBL without `$32` in `$$`, G34).
    LaserModeUnknown,
    /// The job list holds 20 jobs or 256 MiB (`specs/0132`).
    ListFull,
    /// A frame holds a line a frame may not (`specs/0118` 2b, adrs F3): the laser could turn on.
    NotAFrame,
    /// A frame sets `S` above the connector's frame power cap, or above 0 while laser mode is
    /// off or unknown or `$30` is unknown (`specs/0140` criterion 2, ADR zc4t decision 1).
    FramePower,
    /// The job's dialect is not the controller's (`specs/0159` criterion 95).
    DialectMismatch,
    /// The G-code job's mode is not the controller's, or it names none (`specs/0161` 101).
    ModeMismatch,
    /// A canonical job (`rs274ngc`) breaks a rule of the canonical text or of its translation; the
    /// `detail` of the rejection names the line, the word and the text (`specs/bkdk` S1-C21).
    NotCanonical,
}

/// The code of an `Error` message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    /// `Hello` carried another protocol version; the connection closes.
    UnsupportedProtocol,
    /// Not JSON, or a known type with a missing or wrongly typed field.
    Malformed,
    /// A `type` this version does not know.
    UnknownType,
    /// A frame above 1 MiB.
    FrameTooLarge,
    /// The first message was not `Hello`; the connection closes.
    HelloRequired,
    /// The client is not paired or authenticated.
    PairingRequired,
    /// The `job_id` is not the job held or assembled.
    UnknownJob,
    /// The command does not fit the current state.
    WrongState,
    /// A message only the connector sends, or one the job machine does not take.
    UnexpectedMessage,
    /// The connector is in maintenance mode and does not take this message (A3).
    Maintenance,
    /// The setup window of maintenance mode is closed (A5).
    MaintenanceClosed,
    /// `ApplyConfig`, `SetMachineConfig` or `SetToolTable` carried a document that breaks a rule; the message names the field.
    InvalidConfig,
    /// Only an owner may send this, or the connector is configured already (A7, A9).
    OwnerRequired,
    /// No client or connector is called that (A11, A19).
    UnknownName,
    /// `require_home` is set and the controller has not been homed since it was identified; a
    /// job's `Start` and a restart from a line are refused (`specs/0169` 19).
    HomeRequired,
    /// `ReadSettings` for a controller that has no `$` settings (HPGL, GP-GL, fake;
    /// `specs/0174` J13).
    NotAvailable,
    /// The controller's `$$` could not be read: `error:<n>`, no setting line, no `ok` in time, or
    /// a reset, alarm or lost link while it waited (`specs/0174` J13).
    NotRead,
    /// No maintenance task has this id (`specs/zxzg-machine-maintenance`).
    UnknownTask,
    /// The Curvyo app asked to set or lift a settings lock: locks are the connector's own
    /// (ADR xw54).
    LockedAtConnector,
    /// A lock is lifted only on the connector's host, with `curvyoctl` (ADR xw54).
    UnlockLocalOnly,
    /// A `MovePath` target lies outside the travel; nothing is sent (`specs/3q0n` S4c-C10).
    OutsideTravel,
    /// The jog device at the connector is armed with `curvyoctl` on the connector's host only
    /// (`specs/3q0n` S6-C7, ADR 2sak).
    ArmLocalOnly,
    /// An input hook sent a move while it is not armed; nothing reached the controller
    /// (`specs/3q0n` S6-C3).
    NotArmed,
    /// `Resume` or a row's press at a planned tool-change hold while a row before it stands open,
    /// or while the change stands for a failure (`specs/3q0n` S7-C16, ADR bnmk).
    ChangeNotConfirmed,
    /// The probe pin is already closed before a probing leg; nothing was written (`specs/3q0n`
    /// S16-C5).
    ProbeClosed,
    /// A motion, job or point message for a controller that has settings and Stop only
    /// (`LinuxCNC`, `specs/3q0n` S10a-C9): "Not for `LinuxCNC` yet", no byte sent.
    NotForController,
    /// `Auth` with a token 90 days or older (`TOKEN_LIFETIME_DAYS`, `specs/yccg-cloud` criterion
    /// 80): the client pairs again.
    TokenExpired,
    /// The connector holds as many connections as it takes; the last place is kept for an
    /// owner (`specs/yccg-cloud` criterion 78).
    Busy,
    /// A start through the cloud from an app whose `Hello` named a keyring head the connector
    /// does not hold: "This machine waits for your latest change"; the app sends
    /// `KeyringEntries` and starts once more (`specs/yccg-cloud` criterion 75).
    KeyringBehind,
    /// A `SetMachineConfig` or `SetToolTable` named a `base` that is not the stored file's: another owner stored
    /// first. Nothing was stored; the current `MachineConfig` or `ToolTable` follows (`specs/bkdk` S1b-C5, `specs/cac8` C23).
    ConfigChanged,
    /// A request about a machine on a connector that has none (`specs/0177` criterion 4).
    NoMachine,
    /// A request without a machine on a connector that has several (`specs/0177` criterion 4).
    MachineNotNamed,
    /// No machine of this connector has that id (`specs/0177` criterion 5).
    UnknownMachine,
}

impl ErrorCode {
    /// Every code, in the order of the golden files `errors/codes*.json`.
    pub const ALL: [ErrorCode; 33] = [
        ErrorCode::UnsupportedProtocol,
        ErrorCode::Malformed,
        ErrorCode::UnknownType,
        ErrorCode::FrameTooLarge,
        ErrorCode::HelloRequired,
        ErrorCode::PairingRequired,
        ErrorCode::UnknownJob,
        ErrorCode::WrongState,
        ErrorCode::UnexpectedMessage,
        ErrorCode::Maintenance,
        ErrorCode::MaintenanceClosed,
        ErrorCode::InvalidConfig,
        ErrorCode::OwnerRequired,
        ErrorCode::UnknownName,
        ErrorCode::HomeRequired,
        ErrorCode::NotAvailable,
        ErrorCode::NotRead,
        ErrorCode::UnknownTask,
        ErrorCode::LockedAtConnector,
        ErrorCode::UnlockLocalOnly,
        ErrorCode::OutsideTravel,
        ErrorCode::ArmLocalOnly,
        ErrorCode::NotArmed,
        ErrorCode::ChangeNotConfirmed,
        ErrorCode::ProbeClosed,
        ErrorCode::NotForController,
        ErrorCode::TokenExpired,
        ErrorCode::Busy,
        ErrorCode::KeyringBehind,
        ErrorCode::ConfigChanged,
        ErrorCode::NoMachine,
        ErrorCode::MachineNotNamed,
        ErrorCode::UnknownMachine,
    ];
}
