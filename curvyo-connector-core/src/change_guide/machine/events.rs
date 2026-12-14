//! The vocabulary the tool-change guide's state machine is driven by.

use super::{Failure, Row};

/// Something the controller side or an owner did.
#[derive(Debug, Clone, PartialEq)]
pub enum GuideEvent {
    /// The job stands at the `M0` on `line`: Idle with every line before it answered.
    HoldReached {
        /// The 1-based line of the `M0`.
        line: u32,
    },
    /// A status report: the machine position, the work offset, the `A:` accessory state (true
    /// when the spindle or coolant is reported on) and the probe pin (`Pn:P`).
    Report {
        /// The machine position.
        mpos: Option<[f64; 3]>,
        /// The work coordinate offset.
        wco: Option<[f64; 3]>,
        /// What `A:` said; `None` when the report has no `A:`.
        spindle_on: Option<bool>,
        /// Whether the probe pin is set.
        probe_pin: Option<bool>,
    },
    /// `[PRB:x,y,z:1]`: the probe touched at this machine position.
    Probe([f64; 3]),
    /// `[TLO:z]` of `$#`.
    Tlo(f64),
    /// The probe failed: `ALARM:4`, `ALARM:5` or an `error:` on a measuring line.
    ProbeFailed(String),
    /// A jog went out during the hold.
    Jogged,
    /// A homing cycle ran during the hold.
    Homed,
    /// Zero Z was taken during the hold.
    ZeroZ,
}

/// What the connector does for the guide.
#[derive(Debug, Clone, PartialEq)]
pub enum GuideAction {
    /// Write this line to the controller.
    Send(String),
    /// Read `$#`.
    ReadOffsets,
    /// `$X`, `G53 G0 Z<safe>`, then the lines `first` to `last` of the job again.
    Replay {
        /// The first line, 1-based.
        first: u32,
        /// The last line, inclusive.
        last: u32,
        /// The safe Z in machine mm.
        safe_z: f64,
    },
    /// Resume the job; with `to_safe_z` the head first goes to `G53 G0 Z<value>`.
    Resume {
        /// The safe Z when a jog or Home moved the head.
        to_safe_z: Option<f64>,
    },
    /// A line for `admin.log`.
    Log(String),
}

/// Why a press was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum ChangeRefusal {
    /// There is no hold to press in, or the row is not one of it.
    NotHere,
    /// The You rows are not offered yet (the controller has not stopped, or reports the spindle on).
    NotOffered,
    /// This row stands open; the press waits for it.
    Open(Row),
    /// The change stands still for the failure.
    Failed(Failure),
}
