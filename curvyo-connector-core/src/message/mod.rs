//! The message types of protocol version 2 (ADR 0035 §6, ADR 0097 §8, ADR r7rs) as plain data.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::admin::{ClientEntry, ConnectorMode, LogName, Role, Secret};
use crate::config::{ConfigEdit, ConnectorConfig};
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
mod kind;
mod machines;
mod reason;

pub use controller::{ControllerInfo, ControllerSettings, Formats, FrameTakes, State};
pub use job::{DroppedWord, JobKind, JobMode, JobResult, JobTool, Progress, RejectDetail, Wait};
pub use job_list::{
    EntryPoint, InterruptCause, ListEntry, OffsetAxis, OffsetChange, RowNote, ToolChoice, ToolNeed,
};
pub use kind::MessageKind;
pub use machines::{AddedMachine, MachineSummary};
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
        /// The client's own name for itself, sent by an app through the cloud (at most 64
        /// characters, self-declared; `specs/yccg-cloud` criterion 93); absent on the LAN.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        client_name: Option<String>,
        /// The heads of the app's replay of the machine room's keyring, 64 hex each, ascending
        /// (`specs/yccg-cloud` criterion 75); left out outside a machine room.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        keyring_heads: Vec<String>,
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
        /// The app's member id in the connector's machine room, 64 hex, when it is a member
        /// (`specs/yccg-cloud` adrs.md §d.2.6): its removal from the room ends this pairing.
        /// Self-declared; left out otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        member: Option<String>,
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
        /// The tool table of a canonical job (`dialect` `rs274ngc`): the names the translated
        /// header and change pauses use; left out when none, ignored for every other dialect.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tools: Vec<JobTool>,
        /// A frame that repeats lap after lap until it is stopped or ended (ADR zc4t decision
        /// 1); kind `Frame` only, left out when false, ignored by an older connector.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        looped: bool,
        /// The running looped frame this frame replaces at its lap end (ADR zc4t decision 1);
        /// taken only from the loop's own sender, left out when none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replaces: Option<Uuid>,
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
    /// Keeps the looped frame `job_id` alive; the connector stops it when none arrives for 1 s
    /// (ADR zc4t decision 3). Taken only from the loop's own sender.
    FrameKeep {
        /// The looped frame that runs.
        job_id: Uuid,
    },
    /// Ends the looped frame `job_id` after the lap that runs (the Loop toggle was released,
    /// ADR zc4t decision 1). Taken only from the loop's own sender.
    FrameLoopEnd {
        /// The looped frame that runs.
        job_id: Uuid,
    },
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
    /// Asks for the machine config the connector translates canonical jobs with; the answer is
    /// `MachineConfig`, and the connection gets one on every change from then on (any paired
    /// client, `specs/bkdk` S1b-C3).
    GetMachineConfig,
    /// Stores the machine config (owner only, S1b-C2). `config` is raw JSON so that a newer
    /// format, an unknown field or a number out of range is answered `InvalidConfig` with the
    /// field's path and never as a malformed frame; `base` is the `base` of the last
    /// `MachineConfig` the owner saw, `null` for the first store. A stale `base` is
    /// `Error { ConfigChanged }` followed by the current `MachineConfig`.
    SetMachineConfig {
        /// The config as JSON (`machine_formats_core::gcode::MachineConfig`).
        config: serde_json::Value,
        /// The SHA-256 (lower-case hex) of the stored file the owner started from; `null` when
        /// the connector held none.
        base: Option<String>,
    },
    /// Asks for the machine's tool table (tool number, library link, length, cutting values; the pocket is the config's); the
    /// answer is `ToolTable`, and the connection gets one on every change from then on (any
    /// paired client, `specs/cac8` slice 4, C21). An older connector answers `UnknownType`.
    GetToolTable,
    /// Stores the tool table (owner only, C23). `table` is raw JSON so that a newer format, an
    /// unknown field or a number out of range is answered `InvalidConfig` with the field's path
    /// and never as a malformed frame; `base` is the `base` of the last `ToolTable` the owner
    /// saw, `null` for the first store. A stale `base` is `Error { ConfigChanged }` followed by
    /// the current `ToolTable`.
    SetToolTable {
        /// The table as JSON (`tool_table::ToolTable`).
        table: serde_json::Value,
        /// The SHA-256 (lower-case hex) of the stored file the owner started from; `null` when
        /// the connector held none.
        base: Option<String>,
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
    /// Switches one hook-driven output by hand (owner only, `specs/bkdk` S2-C12): the connector
    /// runs the add-on's `set` and pushes `Addons` with its `value`. `value` is 0 to 100; a
    /// switch takes 0 or 100. A pin is written by the controller (S2b-C10) and the switch works
    /// while a job is held (S2b-C11). Refused `Busy` while a job runs, and `NotForController` for
    /// a pin whose dialect writes no pin word; an older connector answers `UnknownType`.
    SetOutput {
        /// The logical output's number in the machine config.
        output: u16,
        /// 0 (off) to 100 (on).
        value: u8,
    },
    /// The configured add-ons, at most 2: the answer to `GetAddons`, then a push to each
    /// connection that asked.
    Addons {
        /// The add-ons in configuration order.
        addons: Vec<crate::addon::AddonEntry>,
        /// The last `end` call failed (the job result stands): "check the pump" (criterion 54);
        /// left out when none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end_failed: Option<crate::addon::AddonFailure>,
        /// The last value the connector set each pin output to, by a job line or by hand
        /// (`specs/bkdk` S2b-C13); left out when none, ignored by an older reader.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pins: Vec<crate::addon::PinValue>,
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
    /// Asks for the connector's machines; answered `Machines` (any paired client).
    GetMachines,
    /// The connector's machines: the answer to `GetMachines`, sent after every login, then again
    /// when the list, a state or a whole percent changes, at most once a second.
    Machines {
        /// One entry per machine, in the configuration's order.
        machines: Vec<MachineSummary>,
    },
    /// Small changes of the configuration, all or none (owner, `specs/0177` MM6); answered
    /// `ConfigApplied`.
    EditConfig {
        /// The changes, applied in order.
        edits: Vec<ConfigEdit>,
    },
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
    /// Asks for a chained log from line `n` on (owner, `specs/yccg-cloud` criterion 81): with
    /// `n = 0` the header and the first lines, else line `n` and the lines after it; at most 1,000
    /// lines, answered by `LogLines` with the raw lines, chain fields included.
    GetLogSince {
        /// Which log.
        log: LogName,
        /// The chain number to start at.
        n: u64,
    },
    /// Rotate credentials (owner, `specs/yccg-cloud` criterion 80): a new TLS key, every token
    /// removed, every other connection closed; a running job goes on.
    Rotate,
    /// Enrols the connector in a machine room of the cloud at `url` (owner, on the local network
    /// or the host only; `specs/yccg-cloud` criterion 67): answered by `EnrolCode`, `EnrolCheck`
    /// and then `Enrolled` or `EnrolFailed`. `replace` moves an enrolled connector (criterion 77).
    Enrol {
        /// The cloud's address as `server_address` canonicalises it.
        url: String,
        /// Leave the current machine room first.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        replace: bool,
    },
    /// Ends the enrolment this connection started; the code stops working.
    CancelEnrol,
    /// The enrolment's one-time code, to type in Curvyo: My devices, Add machine.
    EnrolCode {
        /// The code as printed (`XXXX-XXXX`).
        code: Secret,
        /// Seconds it stays valid.
        expires_in_s: u32,
    },
    /// An app typed the code: the words and its fingerprint to compare with the app's screen.
    EnrolCheck {
        /// The four check words.
        words: Vec<String>,
        /// The app's identity fingerprint, 16 characters in four groups.
        app_fingerprint: String,
        /// The device name the app's sealed hello carried; left out when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        app_name: Option<String>,
    },
    /// The enrolment is done and the connector is in its machine room.
    Enrolled {
        /// The machine room's first 8 hex.
        room_short: String,
        /// The room's account as the cloud names it; empty when it names none.
        owner: String,
    },
    /// The enrolment ended without one.
    EnrolFailed {
        /// Why.
        reason: crate::cloud::EnrolFailure,
        /// With `job-running` on a connector with several machines: the names of those with a
        /// job (`specs/0177` criterion 43); left out otherwise.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        busy: Vec<String>,
    },
    /// Asks for the cloud link's state.
    GetCloud,
    /// Answer to `GetCloud`.
    Cloud {
        /// The cloud's address; left out when not enrolled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        /// The machine room's first 8 hex; left out when not enrolled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        room_short: Option<String>,
        /// The room's account as the cloud last named it; left out when unknown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<String>,
        /// The link's state.
        state: crate::cloud::CloudState,
        /// When the state began, RFC 3339 UTC; left out when not enrolled.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        since: Option<String>,
    },
    /// Keyring entries of the machine room the connector's heads lack (`specs/yccg-cloud`
    /// criterion 75): each the E3 encoding in hex, at most `KEYRING_ENTRIES_MAX`; the connector
    /// checks them by its replay and applies them at once. Answered by `Cloud`.
    KeyringEntries {
        /// The entries, hex.
        entries: Vec<String>,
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
        /// Maintenance, configured or foreground; absent from a connector before slice 5.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<ConnectorMode>,
        /// The head of `admin.log` (`specs/yccg-cloud` criterion 81); a machine's `jobs.log` head
        /// is in its [`MachineSummary`].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        log_heads: Option<crate::admin::LogHeads>,
        /// On a channel through the cloud: the machine room's heads, a pending rotation's next
        /// identity and the TLS key hash (`specs/yccg-cloud` adrs.md §d.2.7, §d.2.9); left out
        /// on the local network and from a connector before slice d.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cloud: Option<crate::cloud::WelcomeCloud>,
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
        /// The machines the change added; left out when none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        added: Vec<AddedMachine>,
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
        /// Which log they are from: a job log is a machine's, `admin.log` the connector's.
        log: LogName,
        /// The lines without their line ends.
        lines: Vec<String>,
    },
    /// Answer to `Rotate`: the caller's fresh token (a caller on the local network), the new TLS
    /// key's SPKI hash and the clients whose pairing ended, the caller excluded.
    Rotated {
        /// The caller's new token; absent for a caller through the cloud.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        token: Option<Secret>,
        /// SHA-256 of the new TLS key's SPKI, 64 lower-case hex characters.
        spki_sha256: String,
        /// The connector's next cloud identity, while the cloud half waits (slice d2c).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        identity_next: Option<String>,
        /// The clients that must pair again.
        unpaired: Vec<crate::admin::Unpaired>,
    },
    /// After a valid `Auth` with a token 45 days or older: its successor. The old token stays
    /// valid until this one is used once, or to its own 90 days.
    TokenRenewed {
        /// The new token.
        token: Secret,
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
        /// The words of a canonical job that were read and dropped; left out when none were.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        warnings: Vec<DroppedWord>,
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
    /// The machine config: the answer to `GetMachineConfig` and to a stored `SetMachineConfig`,
    /// then a push to every other connection that asked (S1b-C2, S1b-C3). Both fields are `null`
    /// while the connector holds none.
    MachineConfig {
        /// The stored file as JSON; a file of a newer format is sent as it is.
        config: Option<serde_json::Value>,
        /// The SHA-256 (lower-case hex) of the stored file.
        base: Option<String>,
    },
    /// The tool table: the answer to `GetToolTable` and to a stored `SetToolTable`, then a push
    /// to every other connection that asked (C21). Both fields are `null` while the connector
    /// holds none.
    ToolTable {
        /// The stored file as JSON; a file of a newer format is sent as it is.
        table: Option<serde_json::Value>,
        /// The SHA-256 (lower-case hex) of the stored file.
        base: Option<String>,
    },
    /// The job is refused.
    JobRejected {
        /// The job.
        job_id: Uuid,
        /// Why.
        reason: RejectReason,
        /// Where a canonical job broke a rule (`NotCanonical`); left out otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<RejectDetail>,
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
        /// The connector exits when the running job ends: a first termination signal arrived
        /// (`specs/yccg-cloud` criterion 124 a); left out when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        exit_after_job: bool,
        /// In `Done { Stopped }`: who stopped the job, as `jobs.log` names it (a client's name,
        /// `terminal` for the connector's own terminal; `specs/yccg-cloud` criterion 119, adrs
        /// §d.7 A2); left out otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stopped_by: Option<String>,
        /// The job is `Paused` because the controller waits for something only it can end (the
        /// tool change at a `LinuxCNC`'s `M6`, `specs/bkdk` S1-C31); left out otherwise, and an
        /// older app shows a plain Paused.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wait: Option<Wait>,
    },
    /// A refusal that keeps the connection open, except where stated.
    Error {
        /// The code.
        code: ErrorCode,
        /// A sentence for the log.
        message: String,
    },
}
