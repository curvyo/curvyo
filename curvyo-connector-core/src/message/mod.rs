//! The message types of protocol version 1 (ADR 0035 §6, ADR 0097 §8) as plain data.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::admin::{ClientEntry, ConnectorMode, LogName, Role, Secret};
use crate::config::ConnectorConfig;
use crate::focus::{Pulse, within_reach};
use crate::jog::{Feed, JogAxis, JogDirection, JogStep, ZeroAxes};
use crate::millimetres::Millimetres;
use crate::move_path::Leg;
use crate::points::{PointKey, PointSet, PointsTable};
use crate::settings_lock::SettingLock;
use crate::settings_table::{SettingKey, SettingResult, SettingWrite, SettingsTable, WriteOutcome};

mod controller;
mod job;
mod job_list;
mod reason;

pub use controller::{ControllerInfo, ControllerSettings, State};
pub use job::{JobKind, JobMode, JobResult, Progress};
pub use job_list::{
    EntryPoint, ListEntry, OffsetAxis, OffsetChange, RowNote, ToolChoice, ToolNeed,
};
pub use reason::{ErrorCode, RejectReason, WriteReason};

pub use crate::dialect::Dialect;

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
        /// A mill: the work offset the owner confirmed with "Workpiece is set up" (adrs X6);
        /// the connector refuses when it is no longer the controller's. Absent means none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workpiece: Option<[Millimetres; 3]>,
        /// A laser: the machine X and Y the head stood at when the owner confirmed the reference
        /// point, one point (adrs X4, X11); the connector shifts the job's lines by it and
        /// refuses when the head has left it. Absent means none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        references: Vec<[Millimetres; 2]>,
        /// A mill: `measured` after New tool and a finished measurement (adrs X7); absent means
        /// the same tool, and no question is asked (Frage d3et B).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tool: Option<ToolChoice>,
    },
    /// Takes the head's machine X and Y, as the connector read them, as reference point `index`
    /// (1 or 2) of a job that has not started (owner only, `specs/x0k2-continue-job` criterion 27,
    /// adrs X15). A second press on the same number replaces the point. The answer is the job's
    /// `ListEntry.references`; a refusal is an `Error` with the cause in words.
    SetJobReference {
        /// The job.
        job_id: Uuid,
        /// 1 or 2.
        index: u8,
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
