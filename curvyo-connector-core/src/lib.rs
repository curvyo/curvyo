//! The machine connector protocol (ADR 0035, ADR 0071): its messages, the version check, who may
//! send what, the configuration, job assembly from chunks and the job state machine. Pure data and logic, no I/O, no clock, builds for wasm32.

#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)
)]

mod access;
pub mod addon;
mod admin;
mod assembly;
mod axis_values;
mod calibrate_mark;
pub mod canonical;
pub mod change_guide;
pub mod cloud;
mod codec;
mod config;
mod connector_address;
mod count;
mod dialect;
pub mod dns_sd;
pub mod duet_config_g;
mod exit_text;
pub mod facts;
mod file_catalogue;
mod file_model;
mod fire_test;
mod fixed_machine;
mod focus;
mod frame_power;
mod frame_text;
pub mod gcode_line;
mod gcode_words;
mod go_position;
mod handshake;
pub mod ini;
mod input_config;
mod input_event;
mod input_restart;
mod job_list;
mod job_map;
mod job_send;
mod jog;
mod jog_arm;
mod jog_devices;
mod jog_end;
mod jog_entry;
mod jog_gamepad;
mod launch;
mod local_settings;
pub mod log_chain;
mod machine;
pub mod machine_config;
pub mod machine_db;
mod machine_id;
mod machine_kind;
pub mod machine_list_controls;
pub mod machine_list_view;
mod message;
mod millimetres;
mod modal;
mod move_path;
mod next_start;
mod points;
mod probe;
mod restart;
mod scope;
mod send_watch;
mod service;
mod settings_catalogue;
mod settings_catalogue_ini;
mod settings_lock;
mod settings_source;
mod settings_table;
mod settings_text;
mod settings_units;
mod setup_edits;
mod setup_form;
pub mod smoothie_config;
mod test_pattern;
pub mod tool_table;
mod turn;
pub mod virtual_duet;
pub mod virtual_grbl;
pub mod virtual_smoothie;

pub use access::{Mode, admit, refusal};
pub use admin::{ClientEntry, ConnectorMode, LogHeads, LogName, Role, Secret, Unpaired};
pub use assembly::{Job, JobShape, MAX_CHUNK_BYTES, MAX_JOB_BYTES};
pub use axis_values::{Acceleration, AxisValues};
pub use calibrate_mark::{MarkAxis, MarkError, mill_legs};
pub use codec::{
    CodecError, Envelope, MAX_FRAME_BYTES, decode, decode_envelope, encode, encode_envelope,
};
pub use config::{
    BusyCause, CONFIG_FORMAT, ConfigEdit, ConfigError, ConnectorConfig, ConnectorFields,
    ConnectorMachine, ControllerConfig, DEFAULT_BAUD, DEFAULT_HOMING_TIMEOUT_S, DEFAULT_HPGL_BAUD,
    DEFAULT_LINES_PER_SECOND, DeviceKey, EditRefused, FlowControl, HOMING_TIMEOUT_S, LogLevel,
    MAX_BAUD, MAX_CLIENT_NAME, MAX_LABEL, MachineFields, apply_edits, busy_cause, busy_state,
    check_client_name, check_text, device_holder, device_key, match_machines, network_address,
    usb_ids,
};
pub use connector_address::{port_here, same_connector};
pub use count::count;
pub use exit_text::exit_text;
pub use file_catalogue::{
    DUET_CATALOGUE, DUET_CODES, FileEntry, SMOOTHIE_CATALOGUE, duet_words, file_entry_of,
    file_position,
};
pub use file_model::{
    KeyChange, apply_for, key_changes, parse_for, plan_for, review_for, rows_for,
};
pub use fire_test::{
    FireOutcome, FireRefusal, MAX_DWELL_MS, MIN_DWELL_MS, STATUS_FRESH, StateFacts, WireFacts,
    fire_lines, fire_state_refusal, fire_wire_refusal,
};
pub use fixed_machine::{FIXED_REASON, identity_change};
pub use focus::{
    ARRIVED, MAX_TARGET, PULSE_GRACE, Pulse, PulseLength, PulsePower, arrived, clamp_target,
};
pub use frame_power::{
    CheckedFrame, FRAME_POWER_CAP_PERMILLE, FrameRefusal, check_frame_power, frame_s_cap,
};
pub use frame_text::{
    FrameMoves, NotAFrame, check as check_frame, check_in as check_frame_in, check_spindle,
};
pub use gcode_words::{pin_word, pin_word_kind};
pub use go_position::{Here, PositionError, SAME_PLACE, position_legs, travel_and_homing};
pub use handshake::{Handshake, Outcome, PROTOCOL_VERSION};
pub use input_config::{InputConfig, MAX_INPUTS, check_inputs, input_environment};
pub use input_event::{
    ABS_HAT0X, ABS_HAT0Y, AXES, DialMap, EV_ABS, EV_KEY, EV_REL, InputEvent, JogIntent, Layout,
    REL_DIAL, REL_WHEEL, STEPS, decode as decode_input_event, is_dial,
};
pub use input_restart::{MAX_BACKOFF, Restarts, STABLE};
pub use job_list::{
    Chain, Dropped, End, Entry, Item, JobList, MAX_BYTES, MAX_ENTRIES, Restored, StopPoint,
    StoredCurrent, StoredList, ToolLength, next as chain_next, restore,
};
pub use job_map::{JobMap, MapOperation};
pub use job_send::{CanonicalLead, NO_CANONICAL, canonical_lead, canonical_refusal, job_messages};
pub use jog::{
    EDGE, Feed, JOG_DEAD_MAN, JogAxis, JogDirection, JogStep, TravelBox, ZeroAxes, clamp,
};
pub use jog_arm::{ARM_IDLE, ARM_WARNING, ArmClock};
pub use jog_devices::{
    DeviceId, DeviceView, DisarmCause, Input, JogDevices, JogOut, MachineFact, PadKey,
};
pub use jog_end::{
    JOG_END_DRIFT_PER_LINE, JOG_END_TOLERANCE, JogTally, LegCheck, leg_check, stopped_short,
};
pub use jog_entry::{
    EntryError, JogClamp, MAX_JOG_DISTANCE, MAX_JOG_FEED, TypedJog, parse_speed, parse_step,
    rapid_jog, typed_jog,
};
pub use jog_gamepad::{DEADZONE_RANGE, DEFAULT_DEADZONE, Mapping, StepButton, XyFrom, ZFrom};
pub use launch::{
    APPLIES_AT_NEXT_START, Child, DEFAULT_LISTEN_PORT, FALLBACK_NAME, Failure, LocalStatus, Look,
    NOT_RUNNING, Observed, Probe, STARTING, STOPPING, StartStep, WAIT_SECONDS, decide,
    decide_start, file_name_for, local_address, sidecar_args,
};
pub use local_settings::{LocalSettings, NetworkMachine, SettingsIssue};
pub use machine::HookDisarmCause;
pub use machine::{
    ConfirmLog, Confirmation, Confirms, ControllerCommand, EXITS_AFTER_JOB, EntryKind, Event,
    FRAME_LOOP_LEASE, ListLog, Machine, Options, Output, PairLog, Peer, People, PointSource,
    ReferenceLog, StartRule, ToolLog,
};
pub use machine_id::MachineId;
pub use machine_kind::MachineKind;
pub use message::{
    AddedMachine, ControllerInfo, ControllerSettings, Dialect, DroppedWord, EntryPoint, ErrorCode,
    Formats, FrameTakes, InterruptCause, JobKind, JobMode, JobResult, JobTool, ListEntry,
    MachineSummary, Message, MessageKind, OffsetAxis, OffsetChange, Progress, RejectDetail,
    RejectReason, RowNote, State, ToolChoice, ToolNeed, Wait, WriteReason,
};
pub use millimetres::Millimetres;
pub use modal::distance_word;
pub use move_path::{Leg, MAX_LEGS, PathError, check_path};
pub use next_start::NextStart;
pub use points::{
    AxesPick, FALLBACK_FEED, GoError, GoTarget, Head, PointError, PointKey, PointSet, PointsTable,
    UnknownPoint, go_legs, line as point_line, lower_leg, lower_legs, read_points,
};
pub use probe::{
    LIMIT_MARGIN_MM, MAX_FEED, MAX_TRAVEL_MM, MIN_TRAVEL_MM, ProbeRefusal, ProbeResult, ProbeSign,
    probe_line, probe_request_refusal, probe_travel_refusal,
};
pub use scope::{Scope, resolve_machine, scope};
pub use send_watch::{Resolution, SendWatch};
pub use service::{
    CutMeter, CutMm, CutRun, DayCount, Done, DoneEntry, HISTORY_LEN, HPGL_STEP_UM, IntervalCall,
    JobMeter, MAX_DAYS, MAX_METRES, MAX_NAME as MAX_SERVICE_NAME, MAX_TENTHS, MIN_DAYS, MIN_METRES,
    MIN_TENTHS, Measure, MetreCount, Now, Reset, RunClock, RunMeasure, RunSeconds, ServiceEntry,
    ServiceError, ServiceInterval, ServiceList, ServiceTask, ServiceUnit, SpindleClock,
    StoredService, UnitEntry, check_name as check_service_name, days_since, legacy_form,
};
pub use settings_catalogue::{
    CATALOGUE, CatalogueEntry, Editor, Group, Unit, entry_of, grouped, out_of_range,
};
pub use settings_catalogue_ini::{
    INI_CATALOGUE, IniCatalogueEntry, ini_entry_of, ini_section_words,
};
pub use settings_lock::{
    APP_SOFTWARE, ArmChange, CTL_SOFTWARE, ClientKind, HOOK_SOFTWARE, LockChange, LockEntry,
    MAX_LOCK_AT, MAX_LOCK_BY, MAX_LOCKS, SettingLock, arm_change, is_host_local, lock_change,
};
pub use settings_source::{
    DUET_PREFIX, INI_PREFIX, KeyKind, NEEDS_ADAPTER, NEEDS_CONFIG_G, NEEDS_SMOOTHIE_LINK,
    SMOOTHIE_PREFIX, SettingsSource, is_duet_code, is_ini_word, is_smoothie_key,
};
pub use settings_table::{
    MAX_WRITE_ROWS, SETTING_TOLERANCE, SettingError, SettingKey, SettingResult, SettingText,
    SettingWrite, SettingsTable, WriteOutcome, WriteValue, check_rows, same,
};
pub use settings_text::{Change, ReadText, WriteRows, diff, read_text, write_rows, write_text};
pub use settings_units::{AxisMask, Microseconds, Milliseconds, Rpm, SettingValue, StepsPerMm};
pub use setup_edits::{MachineRead, SetupRead};
pub use setup_form::{
    OWNER_NEEDED, ReadOnlyCause, SET_WITH_CTL, SetupAccess, Viewer, edits_controller, fixed_line,
    frozen_rows, machine_option, other_kind_rows, setup_access, with_commas,
};
pub use test_pattern::{PatternAxes, test_pattern};
pub use turn::{MATCH, MIN_SPREAD, PointsError, Rigid, Turn};
/// The id type of jobs and frames, so callers need no `uuid` dependency of their own.
pub use uuid::Uuid;
