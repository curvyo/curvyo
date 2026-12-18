//! The message types of protocol version 1 (ADR 0035 §6, ADR 0097 §8) as plain data.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::admin::{ClientEntry, ConnectorMode, LogName, Role, Secret};
use crate::axis_values::{Acceleration, AxisValues};
use crate::config::ConnectorConfig;
use crate::focus::{Pulse, within_reach};
use crate::jog::{Feed, JogAxis, JogDirection, JogStep, ZeroAxes};
use crate::millimetres::Millimetres;
use crate::move_path::Leg;
use crate::points::{PointKey, PointSet, PointsTable};
use crate::settings_lock::SettingLock;
use crate::settings_table::{SettingKey, SettingResult, SettingWrite, SettingsTable, WriteOutcome};

pub use crate::dialect::Dialect;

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

/// What a job is: the work itself or its outline traced with the laser off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobKind {
    /// The job's G-code.
    Job,
    /// The frame: the job's outline, the laser off (`specs/0118` 2b).
    Frame,
}

const fn gcode() -> Dialect {
    Dialect::Gcode
}

/// What a G-code machine drives (`specs/0161` criterion 101, adrs PL29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobMode {
    /// A laser: GRBL's laser mode on.
    Laser,
    /// A spindle or a knife: GRBL's laser mode off.
    Spindle,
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
    /// The job's dialect is not the controller's (`specs/0159` criterion 95).
    DialectMismatch,
    /// The G-code job's mode is not the controller's, or it names none (`specs/0161` 101).
    ModeMismatch,
}

/// How a job ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobResult {
    /// The controller ran all lines.
    Completed,
    /// The maker stopped it.
    Stopped,
    /// The controller reported an error.
    Failed,
}

/// The connector's job state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "name")]
pub enum State {
    /// No controller is attached.
    NoController,
    /// A controller is attached and no job is held.
    Idle,
    /// A job's chunks are arriving.
    Receiving,
    /// A job is assembled and waits for `Start`.
    Ready,
    /// Started, waiting for the button on the connector's host; a waiting `Home` carries no job.
    AwaitingLocalStart,
    /// The controller runs its homing cycle (`Home`); a kept `Ready` job is carried along.
    Homing,
    /// The controller moves the head for a jog (`specs/0118`); a kept `Ready` job is carried along.
    Jogging,
    /// The controller runs a frame (`specs/0118` 2b); a kept `Ready` job is carried along.
    Framing,
    /// The controller moves the head to a go to point (`specs/0118` 2d), laser off; a kept
    /// `Ready` job is carried along.
    Focusing,
    /// The controller fires the go to point's low-power pulse (`specs/0118` 35); a kept `Ready`
    /// job is carried along.
    Pulsing,
    /// The controller is running the job.
    Running,
    /// The job is paused.
    Paused,
    /// The job ended.
    Done {
        /// How it ended.
        result: JobResult,
    },
    /// The controller reported an alarm.
    Alarm,
}

/// Progress of the held job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    /// The job.
    pub job_id: Uuid,
    /// Lines GRBL answered so far, counted in the job file's lines (comments and empty lines
    /// included); a line GRBL holds before answering, such as `M0`, is `line + 1`.
    pub line: u32,
    /// Lines in the job.
    pub lines: u32,
    /// Milliseconds since the start, counted by the caller.
    pub elapsed_ms: u64,
    /// A restart from a line: the line it began at, through its wait, its run and its `Done`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_line: Option<u32>,
    /// A restart moves the head to its line with the laser off; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub entering: bool,
}

/// The controller the connector talks to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControllerInfo {
    /// The controller's own name ("GRBL", "Fake controller").
    pub name: String,
    /// Its firmware version ("1.1h").
    pub firmware: String,
    /// The language it speaks (protocol 1); G-code in a `Welcome` of protocol 0.
    #[serde(default = "gcode")]
    pub dialect: Dialect,
    /// What a G-code controller drives; absent for the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<JobMode>,
    /// The serial port the connector uses; absent for the fake controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    /// The baud rate the connector uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baud: Option<u32>,
    /// The settings the controller reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<ControllerSettings>,
}

/// What the controller reported of its settings (GRBL `$$`); `None` for a value it did not report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControllerSettings {
    /// Laser mode (GRBL `$32`).
    pub laser_mode: Option<bool>,
    /// The S value of full power, rounded (GRBL `$30`).
    pub s_max: Option<u32>,
    /// The travel of X and Y (GRBL `$130`, `$131`).
    pub travel: Option<[Millimetres; 2]>,
    /// The rapid rates in mm/min (GRBL `$110` to `$112`); left out when none was reported
    /// (`specs/0174` J13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rapid: Option<AxisValues<Feed>>,
    /// The accelerations in mm/s² (GRBL `$120` to `$122`); left out when none was reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acceleration: Option<AxisValues<Acceleration>>,
    /// The travel of Z (GRBL `$132`); left out when not reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub travel_z: Option<Millimetres>,
    /// Whether the machine homes (GRBL `$22`); left out when not reported. A machine that cannot
    /// home has no Machine step in Continue job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homing: Option<bool>,
}

/// One job of the connector's job list (`specs/0132`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListEntry {
    /// The job.
    pub job_id: Uuid,
    /// The name sent with it.
    pub name: String,
    /// Its lines.
    pub lines: u32,
    /// Its size in bytes.
    pub bytes: u64,
    /// The client that sent it.
    pub sent_by: String,
    /// 1-based place among the waiting jobs; 0 for the current job and an interrupted one.
    pub position: u32,
    /// Marked "Run next automatically"; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub run_next: bool,
    /// A job that ran when the connector stopped: the line it had reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interrupted_at: Option<u32>,
    /// An interrupted job: the line a restart begins at (`specs/0118` 39); absent when none can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart_line: Option<u32>,
    /// An interrupted job: why a restart is refused now; absent when it would run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart_cause: Option<String>,
    /// An interrupted job's line was stored up to a second before a crash; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub line_approximate: bool,
    /// An interrupted job: the entry points a continue may begin at, the proposed one first, then
    /// each earlier one (`specs/x0k2-continue-job` adrs X2); absent when none can.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entry_points: Vec<EntryPoint>,
}

/// One place an interrupted job may be continued at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntryPoint {
    /// The job line it begins at.
    pub line: u32,
    /// The work X and Y of the move to it, in the text's coordinates.
    pub at: [crate::millimetres::Millimetres; 2],
    /// The operation's name, for a point the job map names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation: Option<String>,
    /// Which pass of the operation it starts, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<u32>,
    /// How many passes the operation has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passes: Option<u32>,
    /// Set on the earliest point only: a tool change precedes it, so Earlier ends at the first
    /// cut of this tool and not at the start of the job; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub after_change: bool,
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
    /// `ApplyConfig` carried a configuration that breaks a rule; the message names the field.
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
}

impl ErrorCode {
    /// Every code, in the order of the golden files `errors/codes*.json`.
    pub const ALL: [ErrorCode; 26] = [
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
    ];
}

/// A line of detail under one row of a file source's table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowNote {
    /// The row.
    pub key: SettingKey,
    /// The words.
    pub text: String,
}

/// One protocol message, one JSON object `{ "type": "<Name>", ... }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Message {
    /// First message from either side.
    Hello {
        /// Protocol version.
        protocol: u32,
        /// Name of the sending program.
        software: String,
        /// Its version.
        version: String,
    },
    /// Pairing with a code.
    Pair {
        /// The pairing code.
        code: String,
        /// A name for the client.
        client_name: String,
    },
    /// Authentication with the pairing token.
    Auth {
        /// The token.
        token: String,
    },
    /// Asks for a `Status`.
    GetStatus,
    /// Asks the controller for its settings with a fresh `$$`; answered `SettingsRead` or an
    /// `Error` (`specs/0174` J13).
    ReadSettings,
    /// Asks the controller for its stored points with a fresh `$#` and `$G`, an owner's only;
    /// answered `PointsRead` or an `Error` (`specs/3q0n` S4c-C2).
    ReadPoints,
    /// Writes one point row of the controller (a stored position, a work zero, the active
    /// system or the temporary offset), an owner's only; answered `PointsWritten` or an `Error`
    /// (ADR sznq decision 2).
    SetPoint {
        /// The row.
        key: PointKey,
        /// What is done to it.
        how: PointSet,
    },
    /// Moves the head, laser off, along legs in machine coordinates, `$J=G53` line by line; it
    /// lives on `JogKeep` like a held jog and ends on `JogStop` or Stop (ADR sznq decision 4).
    MovePath {
        /// One to 64 legs.
        legs: Vec<Leg>,
    },
    /// Fires the laser in place for one step of a power test, an owner's only: `S` and the dwell
    /// in milliseconds, each within the bounds of `fire_test`; answered `FireEnded` when the
    /// laser is off again (ADR p4a3 decision 10). An older connector answers `UnknownType`.
    FireTest {
        /// The spindle value, at most the controller's `$30`.
        s: u32,
        /// The dwell in milliseconds, 50 to 3,000.
        dwell_ms: u32,
    },
    /// Runs one probing leg, an owner's only: `G91 G38.2 <axis><sign><travel> F<feed>` with the
    /// travel as its bound, at the configured feed (`specs/3q0n` S16-C3, ADR 658s). Answered
    /// `Probed` when the leg ended, or an `Error` (`ProbeClosed`, `HomeRequired`, `OutsideTravel`,
    /// `WrongState`) with nothing written. An older connector answers `UnknownType`.
    Probe {
        /// The axis the probe moves on.
        axis: crate::jog::JogAxis,
        /// The direction.
        direction: crate::probe::ProbeSign,
        /// The longest travel, 1 to 500 mm.
        max_travel: Millimetres,
        /// The feed in mm/min.
        feed: crate::jog::Feed,
    },
    /// How a probing leg ended: the machine position of the contact, or the controller's words
    /// when it did not touch, was stopped or was lost; never both.
    Probed {
        /// The contact, when the probe touched.
        contact: Option<[Millimetres; 3]>,
        /// The words of a leg that did not end in a contact.
        text: Option<String>,
    },
    /// How a fire step ended; the laser is off after every outcome.
    FireEnded {
        /// The outcome.
        outcome: crate::fire_test::FireOutcome,
    },
    /// Writes settings, one `$<n>=<v>` per row, an owner's only (ADR fv64); answered
    /// `SettingsWritten` or an `Error`.
    WriteSettings {
        /// The rows, at most 200, every key once.
        rows: Vec<SettingWrite>,
        /// Why the owner writes, when it is more than the table: the one `admin.log` line names
        /// it (ADR p4a3 decision 4). Left out by every other write.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<WriteReason>,
        /// For a file source: the hash of the file as the sender read it; the write is refused
        /// as `Changed` when the file differs now (ADR rgmg decision 5). Left out for GRBL.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file_base: Option<crate::ini::FileHash>,
    },
    /// Locks settings at the connector, an owner's with `curvyoctl` only; answered
    /// `SettingsLocks` (ADR xw54). `all` locks every key of the table the connector read last.
    LockSettings {
        /// The keys to lock.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        keys: Vec<SettingKey>,
        /// Lock every key the connector knows.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        all: bool,
    },
    /// Lifts locks, from `curvyoctl` on the connector's host only; answered `SettingsLocks`.
    UnlockSettings {
        /// The keys to lift.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        keys: Vec<SettingKey>,
        /// Lift every lock.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        all: bool,
    },
    /// Asks for the locks; answered `SettingsLocks`.
    GetSettingsLocks,
    /// Arms the connector's input hook, from `curvyoctl` on the connector's host only; answered
    /// `JogArm` (ADR 2sak decision 6).
    ArmJog,
    /// Disarms it, any owner's; answered `JogArm`.
    DisarmJog,
    /// Asks whether it is armed, any owner's; answered `JogArm`.
    GetJogArm,
    /// The tool-change plan of the held job (`specs/3q0n` S7, ADR bnmk); sent after the job is
    /// ready and before `Start`. An older connector answers `UnknownType`.
    SubmitChangePlan {
        /// The held job.
        job_id: Uuid,
        /// The plan.
        plan: crate::change_guide::ChangePlan,
    },
    /// The job map of a mill job (`specs/x0k2-continue-job` adrs X1): its operations and where
    /// each pass starts; sent like the plan, after the job is ready and before `Start` or while
    /// it waits in the list. An older connector answers `UnknownType`.
    SubmitJobMap {
        /// The held or waiting job.
        job_id: Uuid,
        /// The map.
        map: crate::job_map::JobMap,
    },
    /// An owner confirms a You row of the guide; Measure and Release are the Resume of their
    /// hold. Logged in `admin.log`.
    ConfirmChangeRow {
        /// The row.
        row: crate::change_guide::Row,
    },
    /// An owner asks for the probe again after it did not touch: `$X`, the safe Z, the
    /// measuring lines.
    RetryChange,
    /// Announces a job; `JobChunk`s follow.
    SubmitJob {
        /// The job.
        job_id: Uuid,
        /// A name for the log.
        name: String,
        /// Job or frame.
        kind: JobKind,
        /// The job's language (protocol 1).
        dialect: Dialect,
        /// What the G-code job drives; required for `gcode`, absent for the others.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<JobMode>,
        /// Size of the whole text in bytes.
        bytes: u64,
        /// SHA-256 of the text, lower-case hex.
        sha256: String,
        /// A plotter job's step in µm, which the connector cannot read from the text
        /// (`specs/zxzg-machine-maintenance` MM14); left out when none, ignored by an older
        /// connector.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step_um: Option<u32>,
    },
    /// A piece of the job text.
    JobChunk {
        /// The job.
        job_id: Uuid,
        /// Counts from 0.
        index: u32,
        /// The text.
        text: String,
    },
    /// Starts the held job.
    Start {
        /// The job.
        job_id: Uuid,
    },
    /// Pauses.
    Pause,
    /// Resumes; an add-on pause retries the failed hook call first (ADR gy9m R6).
    Resume {
        /// An owner's "Resume without the add-on": every add-on is skipped for the rest of the
        /// job (a member's is `OwnerRequired`); left out when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        skip_addons: bool,
    },
    /// Stops; idempotent.
    Stop,
    /// Leaves the controller's alarm lock (GRBL `$X`); only in `Alarm` (`specs/0127` G14).
    Unlock,
    /// Runs the controller's homing cycle (GRBL `$H`), from `Idle`, `Ready`, `Done` or `Alarm`
    /// (`specs/0118`); never sent on its own by the app or the connector.
    Home,
    /// Moves the head one step (or, with `hold`, until `JogKeep` stops coming) with the laser off;
    /// an owner only (`specs/0118` criteria 16, 18).
    Jog {
        /// The machine axis.
        axis: JogAxis,
        /// The way along it.
        direction: JogDirection,
        /// The distance of one press.
        step: JogStep,
        /// A held press: the head keeps moving while `JogKeep` arrives; left out when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        hold: bool,
    },
    /// Moves the head by a typed distance at a typed feed, in every other way as `Jog`
    /// (`specs/3q0n` S4-C5, ADR 3yy1); the connector clamps both again.
    JogBy {
        /// The machine axis.
        axis: JogAxis,
        /// The way along it.
        direction: JogDirection,
        /// The distance of one press, above 0 and at most 10,000 mm.
        #[serde(deserialize_with = "crate::jog_entry::jog_distance")]
        distance: Millimetres,
        /// The feed in mm/min, above 0 and at most 100,000.
        #[serde(deserialize_with = "crate::jog_entry::jog_feed")]
        feed: Feed,
        /// A held press: the head keeps moving while `JogKeep` arrives; left out when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        hold: bool,
    },
    /// Keeps a held jog alive; the connector stops it when none arrives for 300 ms.
    JogKeep,
    /// Makes the head's place the work zero of `axes` (GRBL `G10 L20 P1`); an owner only, in
    /// the states a jog is taken in and during the hold at a tool change (`specs/0161` 97).
    SetZero {
        /// X and Y, or Z.
        axes: ZeroAxes,
    },
    /// Ends a jog at once (a released press); not `Stop`: outside a jog it does nothing.
    JogStop,
    /// Moves the head, laser off, to a point in job file coordinates and, with `pulse`, fires one
    /// low-power pulse there on arrival; an owner only (`specs/0118` criteria 34, 35).
    GoToPoint {
        /// X in job file coordinates, within 10,000 mm.
        #[serde(deserialize_with = "within_reach")]
        x: Millimetres,
        /// Y in job file coordinates, within 10,000 mm.
        #[serde(deserialize_with = "within_reach")]
        y: Millimetres,
        /// The pulse; left out when none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pulse: Option<Pulse>,
    },
    /// Moves a waiting job from place `from` to place `to` (both 1-based; owner).
    MoveJob {
        /// The job.
        job_id: Uuid,
        /// The place the app saw it at.
        from: u32,
        /// The place it moves to.
        to: u32,
    },
    /// Removes a waiting job (its sender, or an owner).
    RemoveJob {
        /// The job.
        job_id: Uuid,
    },
    /// Restarts the interrupted job from `line`, the restart line the app showed (owner only,
    /// `specs/0118` 38, `specs/0132` 12).
    RestartFromLine {
        /// The job.
        job_id: Uuid,
        /// The line the owner confirmed.
        line: u32,
    },
    /// Continues the interrupted job at `line`, one of the entry points the app was shown (owner
    /// only, `specs/x0k2-continue-job` adrs X4). `RestartFromLine` is the same for the proposed
    /// entry.
    ContinueJob {
        /// The job.
        job_id: Uuid,
        /// The line the owner confirmed.
        line: u32,
    },
    /// Sets or clears "Run next automatically" on a waiting job (its sender, or an owner).
    SetRunNext {
        /// The job.
        job_id: Uuid,
        /// The new value.
        on: bool,
    },
    /// Asks for the add-ons the connector drives by hooks; the answer is `Addons`, and the
    /// connection gets one on every change of an add-on's usability and the add-on pause cause
    /// in `Status` from then on (ADR gy9m R8).
    GetAddons,
    /// The configured add-ons, at most 2: the answer to `GetAddons`, then a push to each
    /// connection that asked.
    Addons {
        /// The add-ons in configuration order.
        addons: Vec<crate::addon::AddonEntry>,
        /// The last `end` call failed (the job result stands): "check the pump" (criterion 54);
        /// left out when none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end_failed: Option<crate::addon::AddonFailure>,
    },
    /// Asks for the maintenance tasks; the answer is `ServiceTasks`, and the connection gets one
    /// on every change from then on (`specs/zxzg-machine-maintenance`). `units` on any service
    /// call asks for the units form from then on (MM11).
    GetServiceTasks {
        /// The client reads units.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        units: bool,
    },
    /// Adds a maintenance task (owner).
    AddServiceTask {
        /// Its name, 1 to 60 characters.
        name: String,
        /// Its unit and interval.
        #[serde(flatten)]
        interval: crate::service::IntervalCall,
        /// The client reads units.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        units: bool,
    },
    /// Changes a task's name and interval, in the task's unit; the counter stays (owner).
    EditServiceTask {
        /// The task.
        task_id: Uuid,
        /// Its new name.
        name: String,
        /// Its new interval.
        #[serde(flatten)]
        interval: crate::service::IntervalCall,
        /// The client reads units.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        units: bool,
    },
    /// Removes a task (owner).
    RemoveServiceTask {
        /// The task.
        task_id: Uuid,
        /// The client reads units.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        units: bool,
    },
    /// Resets a task's counter to 0 (any paired client).
    MarkServiceDone {
        /// The task.
        task_id: Uuid,
        /// The client reads units.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        units: bool,
    },
    /// Asks for the serial ports of the connector's host (maintenance or owner).
    ListPorts,
    /// Configures the connector: in maintenance mode the sender becomes its owner; in configured
    /// mode an owner replaces the configuration.
    ApplyConfig {
        /// The configuration.
        config: ConnectorConfig,
        /// The sender's name, recorded as the owner in maintenance mode.
        client_name: String,
    },
    /// Asks for the configuration (owner).
    GetConfig,
    /// Issues a pairing code for a client of this name and role (owner).
    IssueCode {
        /// The name the pairing is recorded under.
        client_name: String,
        /// The role it gets.
        role: Role,
    },
    /// Asks for the paired clients (owner).
    ListClients,
    /// Unpairs a client and closes its connections (owner).
    RevokeClient {
        /// Its name.
        name: String,
    },
    /// Asks for the last lines of a log (owner).
    GetLog {
        /// Which log.
        log: LogName,
        /// How many lines, clamped to 1 to 1,000.
        last: u32,
    },
    /// Stops a running job, deletes the connector's state and ends it (owner).
    Reset {
        /// The connector's name, typed by the owner as the confirmation.
        connector_name: String,
    },
    /// Ends the connector (owner): a running job is stopped as on SIGTERM first, but only when
    /// `stop_running` is true; otherwise a running job is answered `WrongState` and nothing stops.
    Shutdown {
        /// The owner confirmed that a running job may be stopped.
        stop_running: bool,
    },
    /// Answer to `Hello` once accepted.
    Welcome {
        /// The connector's name.
        connector_name: String,
        /// The controller, if one is attached.
        controller: Option<ControllerInfo>,
        /// Maintenance, configured or foreground; absent from a connector before slice 5.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<ConnectorMode>,
    },
    /// After `Paired` and after a valid `Auth`, before the `Status`: who this client is.
    Authenticated {
        /// The client's name in `clients.json`.
        client_name: String,
        /// Its role.
        role: Role,
    },
    /// Answer to `ListPorts`: device paths only.
    Ports {
        /// The paths, `/dev/serial/by-id/` names first.
        paths: Vec<String>,
    },
    /// Answer to `ApplyConfig`: in maintenance mode with the new owner's token.
    ConfigApplied {
        /// The owner's token, for a first configuration only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        token: Option<Secret>,
    },
    /// Answer to `GetConfig`.
    Config {
        /// The configuration.
        config: ConnectorConfig,
    },
    /// Answer to `IssueCode`.
    CodeIssued {
        /// The code as printed (`XXXX-XXXX`).
        code: Secret,
        /// Seconds it stays valid.
        expires_in_s: u64,
    },
    /// Answer to `ListClients`.
    Clients {
        /// Every paired client, oldest first.
        clients: Vec<ClientEntry>,
    },
    /// Answer to `RevokeClient`.
    ClientRevoked {
        /// The removed client.
        name: String,
    },
    /// Answer to `GetLog`: raw lines, oldest first.
    LogLines {
        /// The lines without their line ends.
        lines: Vec<String>,
    },
    /// Answer to `Reset`, sent before the connector deletes its state and ends.
    ResetDone,
    /// Answer to `Shutdown`, sent before the connector stops what runs and exits with code 0.
    ShuttingDown,
    /// Answer to `Pair`.
    Paired {
        /// The token for later `Auth`.
        token: String,
    },
    /// Answer to `ReadSettings`, to the asking connection alone.
    SettingsRead {
        /// What the controller reported.
        settings: ControllerSettings,
        /// Every setting it answered, as it printed them; left out when empty.
        #[serde(default, skip_serializing_if = "SettingsTable::is_empty")]
        table: SettingsTable,
        /// The settings locked at the connector; left out when none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        locks: Vec<SettingLock>,
        /// Where the table is from; left out for GRBL.
        #[serde(
            default,
            skip_serializing_if = "crate::settings_source::SettingsSource::is_grbl"
        )]
        source: crate::settings_source::SettingsSource,
        /// The file of a file source, as read; left out for GRBL.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file: Option<crate::ini::SettingsFile>,
        /// Why a file source has no rows (no `ini` path, unreadable file); left out otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<String>,
        /// A line of detail under a row of a file source (a Duet `config.g` parameter another
        /// file sets again, S10c-C2); left out when none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        notes: Vec<RowNote>,
    },
    /// Answer to `ReadPoints`, to the asking connection alone.
    PointsRead {
        /// What `$#` and `$G` printed.
        points: PointsTable,
        /// The locks held at the connector; left out when none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        locks: Vec<SettingLock>,
    },
    /// Answer to `SetPoint`, to the asking connection alone.
    PointsWritten {
        /// What became of the write.
        outcome: WriteOutcome,
        /// The points read after it.
        points: PointsTable,
    },
    /// Answer to `WriteSettings`, to the asking connection alone.
    SettingsWritten {
        /// One result per row, in the request's order.
        results: Vec<SettingResult>,
        /// The table the controller printed after the writes.
        table: SettingsTable,
        /// A file source: the file as it is after the write, or as it is now when a row was
        /// refused as `Changed`; left out for GRBL.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file: Option<crate::ini::SettingsFile>,
    },
    /// Answer to `LockSettings`, `UnlockSettings` and `GetSettingsLocks`: every lock now held.
    SettingsLocks {
        /// The locks, by key.
        locks: Vec<SettingLock>,
        /// How many keys the connector's last read table has ("n of m locked").
        known: u32,
    },
    /// Answer to `ArmJog`, `DisarmJog` and `GetJogArm`: whether the input hook may move the
    /// machine, and for how long it stays armed without a jog.
    JogArm {
        /// Armed now.
        armed: bool,
        /// Whole seconds left before the idle disarm; left out when not armed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        remaining_s: Option<u32>,
        /// Who armed it; left out when not armed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
    },
    /// The job is assembled: `Ready`, or in the job list at `position`.
    JobAccepted {
        /// The job.
        job_id: Uuid,
        /// The 1-based place among the waiting jobs; left out when the job became current.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<u32>,
    },
    /// The job list, pushed on every change and before a connection's first `Status`.
    JobList {
        /// The current job, if the connector holds one.
        current: Option<ListEntry>,
        /// An interrupted job first, then the waiting jobs in order.
        waiting: Vec<ListEntry>,
        /// "Chain stopped: `<state>`" until the next start.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
    },
    /// The maintenance tasks: the answer to every service call, then a push to each connection
    /// that asked with `GetServiceTasks`.
    ServiceTasks {
        /// The units form: the tasks are in `unit_tasks`, `tasks` is empty.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        units: bool,
        /// The Job hours tasks in the order they were added (the form of slice 1).
        tasks: Vec<crate::service::ServiceEntry>,
        /// Every task in the order it was added (the units form).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        unit_tasks: Vec<crate::service::UnitEntry>,
    },
    /// The job is refused.
    JobRejected {
        /// The job.
        job_id: Uuid,
        /// Why.
        reason: RejectReason,
    },
    /// The state, pushed on every change.
    Status {
        /// The state.
        state: State,
        /// Progress, in states that carry it.
        job: Option<Progress>,
        /// Position in millimetres.
        position: Option<[Millimetres; 3]>,
        /// The controller's alarm text.
        alarm: Option<String>,
        /// The sentence that explains the state ("Failed at line 12: No feed rate (error 22)",
        /// "Lost the controller at line 120", "Stopping", "Controller state: Door").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        /// A `Pause` was taken and waits for the controller's first moment to hold (a job's
        /// `$H` runs, `specs/0133`); left out when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pause_pending: bool,
        /// In `AwaitingLocalStart` under the owner rule: the member whose start or resume waits.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        requested_by: Option<String>,
        /// Under the owner rule (configured mode): the held job's name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        job_name: Option<String>,
        /// Under the owner rule: the client that sent the held job.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sent_by: Option<String>,
        /// The controller has been homed since the connector identified it (`specs/0118` 13);
        /// left out when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        homed: bool,
        /// The head's machine position, when the controller reported it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        machine_position: Option<[Millimetres; 3]>,
        /// The controller's work coordinate offset, when the controller reported it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        work_offset: Option<[Millimetres; 3]>,
        /// The frame that runs or waits for a confirmation (`specs/0118` 2b); left out otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame_id: Option<Uuid>,
        /// The go to point's target, clamped to the travel, in job file coordinates, while it
        /// moves, pulses or waits (`specs/0118` 2d); left out otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<[Millimetres; 2]>,
        /// The job holds at a tool change's `M0` (`specs/0161` 99): the comment before it, or
        /// empty; through a jog or Home of the hold too. Left out otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tool_change: Option<String>,
        /// The job paused because an add-on's hook call failed (ADR gy9m R6); only for a
        /// connection that sent `GetAddons`, left out otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        addon_failure: Option<crate::addon::AddonFailure>,
        /// The connector's input hook is armed and may jog (`specs/3q0n` S6-C8, ADR 2sak);
        /// left out when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        hook_armed: bool,
        /// The tool-change guide of the change the job stands in; left out otherwise (`specs/3q0n`
        /// S7-C11, ADR bnmk).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        change: Option<crate::change_guide::GuideView>,
        /// Where the last tool change ended (Stop, a lost connection, an alarm, a door or an
        /// e-stop), until the next job's guide begins; left out otherwise, and a status without
        /// it reads as none (`specs/3q0n` S9-C19, ADR qyhc).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stopped_at: Option<Box<crate::change_guide::StopRecord>>,
    },
    /// A refusal that keeps the connection open, except where stated.
    Error {
        /// The code.
        code: ErrorCode,
        /// A sentence for the log.
        message: String,
    },
}
