//! The tool-change description of a machine (`specs/3q0n` slice 7, ADR 5r7c): how a tool is changed
//! (by hand), where the head stops for it and how the new tool's length is learned, in machine
//! coordinates, with the check that refuses a description the machine cannot do.

use curvyo_document_core::{DocumentSize, Length};

use crate::units::{PlateMm, ProbeFeedMmMin, SpinDownS};

/// The default spin-down dwell in seconds, after `M5` and before the first move (S7-C2).
pub const DEFAULT_SPIN_DOWN_S: f64 = 3.0;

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

/// The machine's travel in machine coordinates: `[min, max]` per axis (ADR 5r7c decision 3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MachineTravel {
    /// The lowest X, Y and Z.
    pub min: [f64; 3],
    /// The highest X, Y and Z.
    pub max: [f64; 3],
}

impl MachineTravel {
    /// GRBL's negative space: `[-size, 0]` per axis, from the work area and the Z travel, until
    /// the editor overrides it from the controller's `$130` to `$132`.
    #[must_use]
    pub fn grbl(area: DocumentSize, z_travel: Length) -> Self {
        Self::sized([area.width.as_mm(), area.height.as_mm(), z_travel.as_mm()])
    }

    /// The same space from the controller's read `$130` to `$132` in mm: `[-size, 0]` per axis.
    /// A size that is not finite counts as 0, so `min <= max` and no check can panic.
    #[must_use]
    pub fn sized(size: [f64; 3]) -> Self {
        Self {
            min: size.map(|s| if s.is_finite() { -s.abs() } else { 0.0 }),
            max: [0.0; 3],
        }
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

    fn contains(&self, p: WorkXy) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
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

/// Why a description is refused; each message names the field and the number (S7-C4).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SetupError {
    /// The safe Z lies outside the machine's Z travel.
    #[error(
        "Safe Z {value:.3} is {} the machine's Z travel ({} to {} mm).",
        if *.above { "above" } else { "below" },
        mm(*.min),
        mm(*.max)
    )]
    SafeZ {
        /// Whether it is above the top, else below the bottom.
        above: bool,
        /// The safe Z that was given, in mm.
        value: f64,
        /// The travel's lowest Z in mm.
        min: f64,
        /// The travel's highest Z in mm.
        max: f64,
    },
    /// A position lies outside the machine's X or Y travel.
    #[error("{axis} {value:.3} is outside the travel ({} to {} mm).", mm(*.min), mm(*.max))]
    Position {
        /// Which position.
        what: &'static str,
        /// The axis that is outside, `X` or `Y`.
        axis: char,
        /// Its value in mm.
        value: f64,
        /// The travel's lowest value on that axis in mm.
        min: f64,
        /// The travel's highest value on that axis in mm.
        max: f64,
    },
    /// The sensor's top is not below the safe Z.
    #[error("Sensor top is not below the safe Z.")]
    SensorTop,
    /// The probe's feed or travel is not usable.
    #[error("Probe distance must be 0 to {} mm.", mm(*.limit))]
    Travel {
        /// The most the travel may be, in mm.
        limit: f64,
    },
    /// Scenario D needs a stock on the page.
    #[error("Plate on the workpiece needs a stock on this page.")]
    NoStock,
    /// The touch point of scenario D lies outside the stock.
    #[error("The touch point lies outside the stock.")]
    OutsideStock,
}

/// `v` in mm with up to three decimals and no trailing zeros ("0", "300", "-60.5").
fn mm(v: f64) -> String {
    let text = format!("{v:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// What the probe may travel at most for `safe_z`, the machine's lowest Z and a plate of
/// `thickness`: the safe Z minus the lowest Z plus the thickness (S7-C8, Proposal).
#[must_use]
pub fn default_travel(safe_z: MachineZ, z_min: f64, thickness: f64) -> Length {
    Length::from_mm((safe_z.get() - (z_min + thickness)).max(0.0))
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

    /// The description against the machine's `travel` and the page's `stock`.
    ///
    /// # Errors
    /// The first [`SetupError`]: the safe Z, a position, the sensor's top, the probe travel, or a
    /// scenario D without a stock or with a touch point off it. Nothing is written from a
    /// description that fails.
    pub fn check(
        &self,
        travel: &MachineTravel,
        stock: Option<&StockTop>,
    ) -> Result<(), SetupError> {
        let z = self.safe_z.get();
        let (zmin, zmax) = (travel.min[2], travel.max[2]);
        if z > zmax + 1e-9 || z < zmin - 1e-9 {
            return Err(SetupError::SafeZ {
                above: z > zmax,
                value: z,
                min: zmin,
                max: zmax,
            });
        }
        let outside = |what: &'static str, p: MachineXy| {
            [(0, 'X', p.x()), (1, 'Y', p.y())]
                .into_iter()
                .find(|(i, _, v)| !(travel.min[*i] - 1e-9..=travel.max[*i] + 1e-9).contains(v))
                .map(|(i, axis, value)| SetupError::Position {
                    what,
                    axis,
                    value,
                    min: travel.min[i],
                    max: travel.max[i],
                })
        };
        if let Some(e) = self.change_at.and_then(|p| outside("Change position", p)) {
            return Err(e);
        }
        if let Some(e) = self.route.iter().find_map(|p| outside("Route", *p)) {
            return Err(e);
        }
        let measured = match self.measure {
            Measure::Plate { at, .. } => outside("Plate position", at),
            Measure::Sensor { at, .. } => outside("Sensor position", at),
            Measure::None | Measure::OnStock { .. } => None,
        };
        if let Some(e) = measured {
            return Err(e);
        }
        match self.measure {
            Measure::Sensor { top, .. } if top.get() >= z || top.get() < travel.min[2] => {
                return Err(SetupError::SensorTop);
            }
            Measure::OnStock { at, .. } => {
                let stock = stock.ok_or(SetupError::NoStock)?;
                if at.is_some_and(|p| !stock.contains(p)) {
                    return Err(SetupError::OutsideStock);
                }
            }
            Measure::None | Measure::Plate { .. } | Measure::Sensor { .. } => {}
        }
        if self.measures() {
            let limit = default_travel(self.safe_z, travel.min[2], self.thickness()).as_mm();
            let t = self.max_probe_travel.as_mm();
            if t <= 0.0 || t > limit + 1e-9 {
                return Err(SetupError::Travel { limit });
            }
        }
        Ok(())
    }
}
