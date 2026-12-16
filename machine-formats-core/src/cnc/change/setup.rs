//! The tool-change description of a machine (`specs/3q0n` slice 7, ADR 5r7c): how a tool is changed
//! (by hand), where the head stops for it and how the new tool's length is learned, in machine
//! coordinates, with the check that refuses a description the machine cannot do.

use crate::units::{Length, PlateMm, ProbeFeedMmMin, SpinDownS};

/// A position in machine X and Y in mm: what the controller reports as `MPos`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MachineXy {
    x: f64,
    y: f64,
}

impl MachineXy {
    /// The position, `None` unless both numbers are finite.
    #[must_use]
    pub fn new(x: f64, y: f64) -> Option<Self> {
        (x.is_finite() && y.is_finite()).then_some(Self { x, y })
    }

    /// X in mm.
    #[must_use]
    pub const fn x(self) -> f64 {
        self.x
    }

    /// Y in mm.
    #[must_use]
    pub const fn y(self) -> f64 {
        self.y
    }
}

/// A position in work X and Y in mm: counted from the work zero of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkXy {
    x: f64,
    y: f64,
}

impl WorkXy {
    /// The position, `None` unless both numbers are finite.
    #[must_use]
    pub fn new(x: f64, y: f64) -> Option<Self> {
        (x.is_finite() && y.is_finite()).then_some(Self { x, y })
    }

    /// X in mm.
    #[must_use]
    pub const fn x(self) -> f64 {
        self.x
    }

    /// Y in mm.
    #[must_use]
    pub const fn y(self) -> f64 {
        self.y
    }
}

/// A height in machine Z in mm: negative below the home position on GRBL.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MachineZ(f64);

impl MachineZ {
    /// The height, `None` unless finite.
    #[must_use]
    pub fn new(mm: f64) -> Option<Self> {
        mm.is_finite().then_some(Self(mm))
    }

    /// The height in mm.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

/// The top of the stock on the page in work X and Y (scenario D).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StockTop {
    /// The lower left corner of the stock's box.
    pub min: WorkXy,
    /// The upper right corner.
    pub max: WorkXy,
}

impl StockTop {
    /// The centre of the box, where scenario D touches by default (S7-C7).
    #[must_use]
    pub fn centre(&self) -> WorkXy {
        WorkXy {
            x: f64::midpoint(self.min.x, self.max.x),
            y: f64::midpoint(self.min.y, self.max.y),
        }
    }
}

/// How the new tool's length is learned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Measure {
    /// Not at all: the operator zeroes Z (scenario A).
    None,
    /// A touch plate of known thickness at a machine position (scenario B).
    Plate {
        /// Where the plate lies.
        at: MachineXy,
        /// Its thickness.
        thickness: PlateMm,
    },
    /// A fixed tool length sensor at a machine position (scenario C).
    Sensor {
        /// Where the sensor is.
        at: MachineXy,
        /// The machine Z of its top.
        top: MachineZ,
    },
    /// A plate on the stock's top (scenario D); `at` `None` is the stock's centre.
    OnStock {
        /// The touch point in work X and Y.
        at: Option<WorkXy>,
        /// The plate's thickness.
        thickness: PlateMm,
    },
}

/// The four scenarios of the slice, derived from [`Measure`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scenario {
    /// A: manual, no measuring.
    Manual,
    /// B: manual, touch plate.
    Plate,
    /// C: manual, fixed tool length sensor.
    Sensor,
    /// D: manual, plate on the workpiece.
    PlateOnStock,
}

impl Scenario {
    /// The scenario's name in the panels (`ux-notes.md` 11.10).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Plate => "Touch plate",
            Self::Sensor => "Tool length sensor",
            Self::PlateOnStock => "Plate on the workpiece",
        }
    }
}

/// How a tool is changed on this machine.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeSetup {
    /// The height every XY move to the change, plate or sensor position is made at.
    pub safe_z: MachineZ,
    /// Where the head stops for the change; `None` stops where Z has retracted.
    pub change_at: Option<MachineXy>,
    /// The dwell after `M5` before anything moves.
    pub spin_down: SpinDownS,
    /// How the length is learned.
    pub measure: Measure,
    /// The probe's feed.
    pub probe_feed: ProbeFeedMmMin,
    /// How far down a probe goes at most.
    pub max_probe_travel: Length,
    /// Waypoints at the safe Z between the change position and the plate or sensor.
    pub route: Vec<MachineXy>,
}

impl ChangeSetup {
    /// The scenario this description is.
    #[must_use]
    pub fn scenario(&self) -> Scenario {
        match self.measure {
            Measure::None => Scenario::Manual,
            Measure::Plate { .. } => Scenario::Plate,
            Measure::Sensor { .. } => Scenario::Sensor,
            Measure::OnStock { .. } => Scenario::PlateOnStock,
        }
    }

    /// The plate's thickness, 0 for a sensor and for no measuring.
    #[must_use]
    pub fn thickness(&self) -> f64 {
        match self.measure {
            Measure::Plate { thickness, .. } | Measure::OnStock { thickness, .. } => {
                thickness.get()
            }
            Measure::None | Measure::Sensor { .. } => 0.0,
        }
    }

    /// Whether the description measures the tool at all.
    #[must_use]
    pub fn measures(&self) -> bool {
        self.measure != Measure::None
    }
}
