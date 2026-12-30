//! The events a job machine takes and the commands it gives the controller side.

use std::time::Duration;

use uuid::Uuid;

use super::Peer;
use crate::focus::{PulseLength, PulsePower};
use crate::jog::{Feed, JogAxis, JogDirection, TravelBox, ZeroAxes};
use crate::message::{ControllerSettings, ErrorCode, Message};
use crate::millimetres::Millimetres;
use crate::move_path::Leg;
use crate::points::{PointKey, PointSet, PointsTable};
use crate::settings_table::{
    SettingKey, SettingResult, SettingText, SettingWrite, SettingsTable, WriteOutcome, WriteValue,
};

/// Something that happened: a message from the app or an event from the controller side.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // one value per event, never stored in bulk
pub enum Event {
    /// A message from a paired, greeted client, or from the host itself.
    Message(Message, Peer),
    /// A controller was attached.
    ControllerConnected,
    /// The controller was lost; a job in flight is dropped and named in the detail.
    ControllerLost,
    /// The controller was lost for the reason in `detail`, which the app shows in place of the
    /// line count; a job in flight is dropped (`specs/0142`, the homing cap).
    ControllerLostWith {
        /// The sentence ("Lost the controller: homing took longer than 120 s").
        detail: String,
    },
    /// The controller got through `line` lines; `elapsed_ms` is counted by the caller.
    Progress {
        /// Lines done.
        line: u32,
        /// Milliseconds since the start.
        elapsed_ms: u64,
    },
    /// The controller reports its position.
    Position([Millimetres; 3]),
    /// The controller ran every line.
    JobFinished {
        /// Milliseconds since the start.
        elapsed_ms: u64,
    },
    /// The controller reported an error while running.
    JobFailed {
        /// Milliseconds since the start.
        elapsed_ms: u64,
    },
    /// The controller failed the job, running or paused, for the reason in `detail`.
    JobFailedWith {
        /// Milliseconds since the start.
        elapsed_ms: u64,
        /// The sentence the app shows ("Failed at line 12: No feed rate (error 22)").
        detail: String,
    },
    /// The controller raised an alarm.
    Alarm {
        /// Its text.
        text: String,
    },
    /// The alarm was cleared.
    AlarmCleared,
    /// The button on the connector's host was pressed.
    LocalStartPressed,
    /// A client connection that sent a job ended; a job still being received is dropped
    /// (back to `Idle`), a job that is `Ready` or further is not affected.
    ClientDisconnected,
    /// The connection that sent the job `job_id` ended: that job's transfer is dropped if it is
    /// still arriving, and no other (`specs/0125` S19, `specs/0132` L2).
    TransferAbandoned {
        /// The job.
        job_id: Uuid,
    },
    /// The chain's decision when a job ended (made inside the machine, carried out by the
    /// caller as the next event): the first waiting job `job_id` starts.
    RunNext {
        /// The job.
        job_id: Uuid,
    },
    /// The controller waits for something only it can end, a tool change at a `LinuxCNC`'s `M6`
    /// (`true`: `Running` becomes `Paused` with the wait named; `false`: it runs again;
    /// `specs/bkdk` S1-C31). Curvyo's Resume does not end it.
    ToolWait(bool),
    /// A start the controller refused after the job went `Running`, for the sentence's reason
    /// (`LinuxCNC`: "No control of `LinuxCNC`"): nothing ran, the job is `Ready` again.
    StartRefused {
        /// The sentence ("No control of `LinuxCNC`").
        text: String,
    },
    /// The controller ended the run without the job being done and without a Stop (an error text,
    /// the link lost): the job is `Done { Failed }` with `detail`, and an interrupted entry of the
    /// list, so Continue can offer a line (`specs/bkdk` S1-C30).
    JobInterrupted {
        /// Milliseconds since the start.
        elapsed_ms: u64,
        /// The sentence ("Cannot do g1 with zero feed rate").
        detail: String,
    },
    /// The controller holds the job (asked for or not): `Running` becomes `Paused`.
    Held,
    /// The controller holds the job at a tool change's `M0`: GRBL stands Idle with every line
    /// before it answered; `Running` becomes `Paused`, and Jog, Zero and Home are taken
    /// (`specs/0161` criterion 99).
    ChangeHeld,
    /// grblHAL stands in its `Tool` state at the job's `M6` and waits for a cycle start: the same
    /// hold as `ChangeHeld`, with the words the connector read from the job's `M6` line ("Tool
    /// change: T2"), since the lines of the job were answered long before.
    ToolHeld {
        /// The words of the hold; empty when the job names no tool there.
        words: String,
    },
    /// The connector wrote `line` itself, on the resume from a tool change's hold (`specs/0161`
    /// 99): for `jobs.log`; the job machine changes nothing.
    LineAdded {
        /// The line ("G90 G0 Z30").
        line: String,
    },
    /// The controller runs the held job again.
    Resumed,
    /// The controller confirms that a stop ended: the job is `Done { Stopped }`.
    Stopped,
    /// The controller wrote the last line of a looped frame's lap (ADR zc4t decision 5): the
    /// machine answers with `FrameLap` unless the loop ends.
    LapWritten,
    /// The controller refused the next lap's frame (outside the travel, `detail` says by how
    /// much) and repeats the last good lap instead (ADR zc4t decision 5).
    LapRefused {
        /// The sentence ("Outside the travel by 12 mm").
        detail: String,
    },
    /// The connection that holds the looped frame closed (ADR zc4t decision 3): the frame stop.
    FrameLoopGone,
    /// A Stop ended a job the controller never ran (a Duet's gate, upload or read-back): the job is
    /// `Done { Stopped }` with no interrupted row, nothing ran to continue (`specs/bkdk` UX 8.5).
    StoppedBeforeStart,
    /// The controller could not confirm a stop: the job is dropped, `NoController`.
    StopUnconfirmed,
    /// Why there is no controller ("Port /dev/ttyUSB0 not found"); only in `NoController`.
    NoControllerDetail {
        /// The sentence.
        detail: String,
    },
    /// The controller reports a state outside the job's states ("Door"); `None` once it left it.
    ControllerWord(Option<String>),
    /// Whether the controller's laser mode is off: jobs are refused while it is (G34).
    LaserModeOff(bool),
    /// Whether the controller's laser mode could not be read: jobs are refused while so (G34).
    LaserModeUnknown(bool),
    /// The controller ended its homing cycle (GRBL's `ok` to `$H`, `specs/0118` M2).
    Homed,
    /// The controller says the machine is not homed any more (`LinuxCNC`'s joints, which the
    /// operator homes at the controller); the flag a `Homed` set goes.
    NotHomed,
    /// The controller refused the homing cycle and stays where it was (GRBL `error:<n>` to `$H`).
    HomingFailed {
        /// The sentence the app shows ("Homing is not enabled (error 5)").
        detail: String,
    },
    /// The time since the connector's start, for the jog's dead-man; the machine has no clock.
    Clock(Duration),
    /// `curvyoctl jog arm` was taken: the input hook may move the machine until it idles for
    /// ten minutes (`specs/3q0n` S6-C3, C4).
    HookArm {
        /// The client that armed it.
        by: String,
    },
    /// The input hook is disarmed for `cause`; a jog it runs is cancelled (S6-C5, C6).
    HookDisarm(super::HookDisarmCause),
    /// The controller finished the jog (or its cancel): the head stands, nothing is owed.
    JogEnded,
    /// The controller refused a jog (GRBL `error:15` and the like): the head stands.
    JogFailed {
        /// The sentence the app shows ("Jog beyond the travel (error 15)").
        detail: String,
    },
    /// `[PRB:x,y,z:1]`: the probe touched at this machine position; `None` for `:0` (S7-C6, S7-C9).
    ChangeProbe(Option<[Millimetres; 3]>),
    /// The probe of a measuring line failed: `ALARM:4`, `ALARM:5` or an `error:` on a line of it;
    /// the controller side keeps the job held (S7-C9).
    ChangeProbeFailed {
        /// The controller's text.
        text: String,
    },
    /// `[TLO:z]` of the guide's `$#` read.
    ChangeTlo(f64),
    /// The parts of a status report the guide reads: `A:` (the spindle or coolant on) and `Pn:P`.
    ChangeReport {
        /// What `A:` said; `None` when the report has none.
        spindle_on: Option<bool>,
        /// Whether the probe pin is set; `None` when the report has no `Pn:`.
        probe_pin: Option<bool>,
    },
    /// The controller restarted without being asked (a banner outside a stream): the position
    /// is not trusted any more, and a jog ends.
    ControllerReset,
    /// The controller reports where the head is in machine coordinates and its work offset;
    /// `None` for what the report did not carry.
    MachinePosition {
        /// The machine position.
        machine: Option<[Millimetres; 3]>,
        /// The work coordinate offset.
        offset: Option<[Millimetres; 3]>,
    },
    /// The controller's planner holds this many blocks (GRBL `$I`, `[OPT:V,15,128]`).
    Planner {
        /// The blocks.
        blocks: u32,
    },
    /// A restart from a line: the head stands at the start of its line, the job's own lines
    /// run from now on (`specs/0118` 2e, adrs R9).
    EntryReached,
    /// The controller cannot hold now (a job's `$H` runs) and holds at its first safe moment;
    /// `Running` keeps the pause pending until `Held` (`specs/0133` P3).
    PauseDeferred,
    /// As [`Event::PauseDeferred`], but the controller holds once it has worked off what it
    /// already took (Smoothieware's queue, a Duet pausing or uploading): the status says so with
    /// `wait` and the app shows no "Pause after homing" (`specs/bkdk` UX 8.5).
    PauseDraining,
    /// The box the controller's travel allows in machine coordinates, `None` while unknown
    /// (`$130`, `$131` not reported): a go to point is clamped into it before it moves
    /// (`specs/0118` adrs P4).
    Travel(Option<TravelBox>),
    /// The tool number `LinuxCNC` reports in the spindle (`get tool`), `None` while unknown: a
    /// continue refuses when the job's tool at its line is another (`specs/bkdk` S1-C34).
    ControllerTool(Option<i64>),
    /// A command to the controller was refused without ending anything (a `NAK` to `Pause`):
    /// its words go in the status detail while the state stays.
    CommandRefused {
        /// The cause, in words.
        text: String,
    },
    /// The go to point's target as the controller clamped it to the travel, in job file
    /// coordinates (`specs/0118` adrs P4); the move ends with `JogEnded` or `JogFailed`.
    GoToTarget {
        /// The clamped target.
        target: [Millimetres; 2],
    },
    /// The pulse block ran to its own `M5` (`specs/0118` 35 b).
    PulseEnded,
    /// The controller refused a line of the pulse block and switched the beam off.
    PulseFailed {
        /// The sentence the app shows.
        detail: String,
    },
    /// The controller wrote no pulse (laser mode off or unknown, `$30` unknown, or `S` below 1).
    PulseSkipped,
    /// The controller wrote no fire step and says why (a stale status, an open door, `S` above
    /// `$30`; ADR p4a3 decision 10).
    FireRefused {
        /// The sentence the app shows.
        detail: String,
    },
    /// A probing leg ended at the controller (`specs/3q0n` S16-C3, C4).
    ProbeEnded(crate::probe::ProbeResult),
    /// The controller's fresh `$$` was read (`specs/0174` J15); the hub answers the waiting
    /// connections, the job machine changes nothing.
    SettingsRead(ControllerSettings, SettingsTable),
    /// The `$$` could not be read, for the sentence's reason (`NotRead`).
    SettingsNotRead(String),
    /// The controller has no `$` settings (`NotAvailable`).
    SettingsNotAvailable,
    /// The controller refused the read at once, for the sentence's reason (`WrongState`).
    SettingsRefused(String),
    /// A write ended: every row's result and the table read after it (`ADR fv64`).
    SettingsWritten {
        /// One result per row, in the request's order.
        results: Vec<SettingResult>,
        /// The table after the writes.
        table: SettingsTable,
    },
    /// A file source's settings were read (ADR rgmg): the table of the file, the file itself, or
    /// the cause it has no rows. The hub answers like for `SettingsRead`.
    FileSettingsRead {
        /// Which file source it is.
        source: crate::settings_source::SettingsSource,
        /// The rows of the file.
        table: SettingsTable,
        /// The file as read, `None` when it could not be.
        file: Option<crate::ini::SettingsFile>,
        /// Why there are no rows, in words.
        cause: Option<String>,
        /// A row the file sets and another file sets again (a Duet `config.g`).
        notes: Vec<crate::message::RowNote>,
    },
    /// A write to a file source ended: every row's result, the table and the file as they are now.
    FileSettingsWritten {
        /// One result per row.
        results: Vec<SettingResult>,
        /// The table of the file now.
        table: SettingsTable,
        /// The file now.
        file: Option<crate::ini::SettingsFile>,
    },
    /// A file source took `key` from `old` to `new`; the hub logs it with the file and backup.
    FileSettingLogged {
        /// The key.
        key: SettingKey,
        /// The value before.
        old: SettingText,
        /// The value after.
        new: SettingText,
        /// The file's path.
        file: String,
        /// The backup's path.
        backup: String,
    },
    /// The controller's `$#` and `$G` were read (`specs/3q0n` S4c-C2); the hub answers the
    /// waiting connection, the job machine changes nothing.
    PointsRead(PointsTable),
    /// The points could not be read, for the sentence's reason (`NotRead`).
    PointsNotRead(String),
    /// The controller took no points operation now, for the sentence's reason (`WrongState`).
    PointsRefused(String),
    /// A write on a point row ended: what became of it, the line written (empty when none) and
    /// the points read after it.
    PointsDone {
        /// What became of the line.
        outcome: WriteOutcome,
        /// The line that went out, for `admin.log`.
        line: String,
        /// The table read after it.
        points: PointsTable,
    },
    /// A point row was written (the line that went out): a work Z in it is the proof a new tool's
    /// Z needs since the stop (`specs/x0k2-continue-job` adrs X7).
    PointWritten {
        /// The line that went out.
        line: String,
    },
    /// The controller answered a pin word of `ControllerCommand::SetPin` (`specs/bkdk` S2b-C10): `ok`,
    /// or `error:n` with the controller's own text in `error`; the pin value stands as it was then.
    PinAnswered {
        /// The controller's pin number the word named.
        pin: u32,
        /// The cause when the controller refused the word, `None` for `ok`.
        error: Option<String>,
        /// The word was refused because the controller still owes answers to the job's lines
        /// (internal, not on the wire): the hub answers `Busy`.
        busy: bool,
    },
    /// A Zero X Y or Zero Z was refused before any line went out (no `$G` answer, "Active
    /// system not known"): the status carries the sentence (`specs/3q0n` S4c-C16).
    ZeroRefused(String),
    /// What the controller is, for the translation of a canonical job (`specs/bkdk` S1-C20): its
    /// family and the `S` maximum it reports. A controller that never says it takes no canonical job.
    ControllerFacts(crate::canonical::CanonicalFacts),
    /// Whether the controller has homing enabled (`$22`), when it is known: a path is refused
    /// unhomed only then.
    HomingEnabled(Option<bool>),
    /// The controller took `key` from `old` to `new`; the hub logs it.
    SettingLogged {
        /// The setting.
        key: SettingKey,
        /// The value the connector's own fresh read held.
        old: Option<SettingText>,
        /// The value written.
        new: WriteValue,
    },
    /// A write ended before any row was sent, or cannot be done at all: the code and sentence of
    /// the `Error` the asking connection gets.
    SettingsWriteFailed {
        /// `WrongState`, `NotRead` or `NotAvailable`.
        code: ErrorCode,
        /// The sentence.
        text: String,
    },
}

/// What the transport has to tell the controller.
#[derive(Debug, Clone, PartialEq)]
pub enum ControllerCommand {
    /// Stream the held job.
    Start {
        /// The job.
        job_id: Uuid,
    },
    /// Stream the held job from `from_line`: the `entry` lines first (they take the head there
    /// with the laser off and set the state of the line), then the job's lines from `from_line`;
    /// `target` is the work position the travel ends at, for the travel check.
    StartAt {
        /// The job.
        job_id: Uuid,
        /// The first job line.
        from_line: u32,
        /// The lines before it.
        entry: Vec<String>,
        /// The work X and Y the travel moves to.
        target: [Millimetres; 2],
        /// The controller has been homed since it was identified.
        homed: bool,
    },
    /// Hold the stream.
    Pause,
    /// Continue the stream.
    Resume,
    /// End the stream.
    Stop,
    /// Leave the controller's alarm lock.
    Unlock,
    /// The job has a tool-change plan: these inclusive line ranges are measuring lines, on whose
    /// probe failure the stream stays held (`specs/3q0n` S7-C9).
    ChangeRanges(Vec<(u32, u32)>),
    /// Write this line while the job stands at a hold (the guide's `G49`, `G43.1`).
    ChangeLine(String),
    /// Read `$#` for the guide and report its `[TLO:]` as `ChangeTlo`.
    ChangeOffsets,
    /// `$X`, `G53 G0 Z<safe_z>`, then lines `first` to `last` of the job again.
    ChangeReplay {
        /// The first line, 1-based.
        first: u32,
        /// The last line, inclusive.
        last: u32,
        /// The safe Z in machine mm.
        safe_z: f64,
    },
    /// Resume from a planned hold; with `to_safe_z` the head first goes to `G53 G0 Z<value>`.
    ResumePlanned {
        /// The safe Z when a jog or Home moved the head.
        to_safe_z: Option<f64>,
    },
    /// Write one pin word (`M64 P3`, `M65 P3`, `M68 E1 Q40`) to the controller at once, outside
    /// the job's stream (`specs/bkdk` S2b-C10); answered by `Event::PinAnswered`. Every controller
    /// but GRBL refuses it.
    SetPin {
        /// The word.
        line: String,
    },
    /// Run the controller's homing cycle.
    Home,
    /// Trace the frame of `frame_job()` with the laser off; `homed` lets the controller check it
    /// against the travel.
    Frame {
        /// The frame.
        job_id: Uuid,
        /// The controller has been homed since it was identified.
        homed: bool,
        /// The frame loops: the controller raises `LapWritten` at each lap's last written line
        /// and waits for no `Idle` (ADR zc4t decision 5).
        looped: bool,
    },
    /// Append the next lap of the looped frame to its stream: `frame_job()`, the replacement
    /// `job_id` or the same frame again; checked again by the controller (ADR zc4t decision 5).
    FrameLap {
        /// The frame of the next lap.
        job_id: Uuid,
    },
    /// Move the head one step with the laser off; `homed` lets the controller clamp it.
    Jog {
        /// The machine axis.
        axis: JogAxis,
        /// The way along it.
        direction: JogDirection,
        /// The distance.
        distance: Millimetres,
        /// The feed before the controller's own cap.
        feed: Feed,
        /// The controller has been homed since it was identified.
        homed: bool,
    },
    /// Move the head continuously until `JogCancel`, with the laser off.
    JogHold {
        /// The machine axis.
        axis: JogAxis,
        /// The way along it.
        direction: JogDirection,
        /// The feed before the controller's own cap.
        feed: Feed,
        /// The controller has been homed since it was identified.
        homed: bool,
    },
    /// End the jog now; the position stays.
    JogCancel,
    /// Make the head's place the work zero of `axes` (`specs/0161` criterion 97).
    SetZero {
        /// X and Y, or Z.
        axes: ZeroAxes,
    },
    /// Move the head with the laser off to `target` (job file coordinates), already clamped to
    /// the travel by core; the controller clamps it again with the same inputs before it writes
    /// the jog and answers with `GoToTarget`, the target it moves to (`specs/0118` 2d, P4).
    GoTo {
        /// The target, clamped by core.
        target: [Millimetres; 2],
        /// The feed before the controller's own cap.
        feed: Feed,
    },
    /// Send `$$` and report what the controller answers (`specs/0174` J15); the job machine
    /// is not involved, so it never gives this command itself.
    ReadSettings,
    /// Send `$#` then `$G` and report what the controller answers (`specs/3q0n` S4c-C2).
    ReadPoints,
    /// Write one point row, then read the points again (ADR sznq decision 2).
    SetPoint {
        /// The row.
        key: PointKey,
        /// What is done to it.
        how: PointSet,
    },
    /// Move the head, laser off, along `legs` in machine coordinates, one `$J=G53` line each, in
    /// order; the move ends with `JogEnded` or `JogFailed` (ADR sznq decision 4).
    MovePath {
        /// The legs, already checked.
        legs: Vec<Leg>,
        /// The controller has been homed since it was identified.
        homed: bool,
    },
    /// Write these settings (ADR fv64): a fresh `$$`, one line per row that changes, a final `$$`.
    WriteSettings {
        /// The rows.
        rows: Vec<SettingWrite>,
        /// A file source: the hash of the file the sender read.
        file_base: Option<crate::ini::FileHash>,
    },
    /// Fire the laser in place for one step of a power test (ADR p4a3 decision 10): the pulse
    /// block with this `S` and dwell; the step ends with `PulseEnded`, `PulseFailed`,
    /// `FireRefused` or the stop of G12.
    Fire {
        /// The spindle value.
        s: u32,
        /// The dwell in milliseconds.
        dwell_ms: u32,
    },
    /// Run one probing leg: the controller asks for a fresh status first, refuses a closed
    /// probe, writes the `G38.2` line alone and ends with `ProbeEnded` (ADR 658s decision 1).
    Probe {
        /// The axis.
        axis: JogAxis,
        /// The direction.
        direction: crate::probe::ProbeSign,
        /// The travel in mm, already checked.
        travel: Millimetres,
        /// The feed in mm/min.
        feed: Feed,
    },
    /// Fire one low-power pulse where the head stands, the beam off again after `length`.
    Pulse {
        /// The power in per mille of the controller's full power.
        power: PulsePower,
        /// The length.
        length: PulseLength,
    },
}
