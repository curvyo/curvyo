//! The wire types of the connector's job state, with what it knows of its controller.

use super::{Dialect, JobMode, JobResult};
use crate::axis_values::{Acceleration, AxisValues};
use crate::jog::Feed;
use crate::millimetres::Millimetres;
use serde::{Deserialize, Serialize};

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
    /// The serial port or network address the connector uses, for itself: `Machines` never carries
    /// it (`specs/0177` criterion 22). Absent for the fake controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    /// The baud rate the connector uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baud: Option<u32>,
    /// The settings the controller reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<ControllerSettings>,
    /// The dialect keys a canonical job may be translated to for this controller (`mill-grbl`,
    /// `laser-grbl`, ...); left out when the controller takes no canonical job (`specs/bkdk`
    /// S1-C38, ADR 3vpj decision 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialect_keys: Option<Vec<String>>,
}

/// What the machine's frames take (`frame` of the machine in `Machines`, ADR zc4t decision 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameTakes {
    /// The connector loops a frame (`SubmitJob.looped`, `FrameKeep`, `FrameLoopEnd`).
    pub looped: bool,
    /// The highest frame power the connector takes, in tenths of a percent of the controller's
    /// maximum `S`; 0 takes laser-off frames only.
    pub power_cap_permille: u16,
}

impl FrameTakes {
    /// What this build takes with a controller that does (`loops`) or does not loop a frame:
    /// a controller that loops (GRBL) also takes frame power up to the cap; any other takes
    /// laser-off frames only.
    #[must_use]
    pub const fn of(loops: bool) -> Self {
        Self {
            looped: loops,
            power_cap_permille: if loops {
                crate::frame_power::FRAME_POWER_CAP_PERMILLE
            } else {
                0
            },
        }
    }
}

/// What the connector's text formats take (`formats` of the machine in `Machines`, `specs/bkdk` S1-C38).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Formats {
    /// The version of the formats crate the connector was built with (`0.1.0` while it is a
    /// workspace member, its release tag after the cut).
    pub version: String,
    /// The versions of the canonical text the connector reads (the `<v>` of the E1 line).
    pub canonical: Vec<u32>,
    /// The versions of the machine config the connector reads and stores (`specs/bkdk` S2-C13);
    /// absent from a connector before slice 2, which reads format 1 only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config: Vec<u32>,
}

impl Formats {
    /// The machine config formats the connector reads: absent is `[1]`.
    #[must_use]
    pub fn config_versions(&self) -> Vec<u32> {
        if self.config.is_empty() {
            vec![1]
        } else {
            self.config.clone()
        }
    }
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

const fn gcode() -> Dialect {
    Dialect::Gcode
}
