//! The tool changer of a machine (`specs/3q0n` slice 9, ADR qyhc decision 1): its magazine
//! pockets, the drawbar word, the length sensor and the route between them, in machine
//! coordinates, with the check that refuses a changer the machine cannot reach.

use curvyo_document_core::Length;

use crate::change_setup::{
    ChangeSetup, MachineTravel, MachineXy, MachineZ, Measure, SetupError, default_travel,
};
use crate::units::{DrawbarDwellS, ProbeFeedMmMin, SpinDownS};

/// Two pockets closer than this (mm) are one position (S9-C1).
pub const POCKET_GAP_MM: f64 = 1.0;

/// Who runs the change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangerPath {
    /// Curvyo writes the moves (the pockets, the drawbar, the sensor); any GRBL-family
    /// controller runs them.
    Written,
    /// The controller's own changer runs `T<n> M6` (grblHAL); Curvyo shows the configured
    /// sequence labelled "Controller does this".
    ControllerMacro,
}

/// One magazine pocket: the tool it holds and where the head picks it up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pocket {
    /// The T number of the tool that lives here.
    pub tool: u32,
    /// The pocket's machine X and Y; it is approached vertically only.
    pub at: MachineXy,
    /// The machine Z at which the drawbar lets go of or takes the tool.
    pub pick_z: MachineZ,
}

/// The output that opens the drawbar; `M9` closes it (the only outputs GRBL has).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawbarWord {
    /// `M7`: mist (stock GRBL builds often have it disabled).
    Mist,
    /// `M8`: flood.
    Flood,
}

impl DrawbarWord {
    /// The G-code word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Mist => "M7",
            Self::Flood => "M8",
        }
    }
}

/// The drawbar: output on means released, so a reset, an alarm or `M9` leaves the tool clamped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawbar {
    /// The word that opens it.
    pub word: DrawbarWord,
    /// The dwell after each drawbar word.
    pub dwell: DrawbarDwellS,
}

/// The fixed tool length sensor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sensor {
    /// Where it is, in machine X and Y.
    pub at: MachineXy,
    /// The machine Z of its top.
    pub top: MachineZ,
}

/// The changer of a machine.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangerSetup {
    /// Who runs the change.
    pub path: ChangerPath,
    /// The magazine, one row per pocket.
    pub pockets: Vec<Pocket>,
    /// The drawbar.
    pub drawbar: Drawbar,
    /// The length sensor.
    pub sensor: Sensor,
    /// The height every XY move of the change is made at.
    pub safe_z: MachineZ,
    /// The dwell after `M5` before anything moves.
    pub spin_down: SpinDownS,
    /// The probe's feed.
    pub probe_feed: ProbeFeedMmMin,
    /// How far down the probe goes at most.
    pub max_probe_travel: Length,
    /// Waypoints at the safe Z between the pockets and the sensor.
    pub route: Vec<MachineXy>,
}

/// Why a changer is refused; each message names the field (S9-C1).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ChangerError {
    /// The shared checks (safe Z, route waypoints, probe travel).
    #[error("{0}")]
    Setup(#[from] SetupError),
    /// A pocket lies outside the travel.
    #[error("Pocket {pocket} is outside the travel.")]
    PocketOutside {
        /// The 1-based pocket.
        pocket: usize,
    },
    /// A pocket's pick height lies outside the Z travel or above the safe Z.
    #[error("Pocket {pocket}: the pick height must lie in the Z travel, not above the safe Z.")]
    PickHeight {
        /// The 1-based pocket.
        pocket: usize,
    },
    /// Two pockets are within 1 mm of each other.
    #[error("Pocket {pocket} is within 1 mm of pocket {other}.")]
    PocketsClose {
        /// The later pocket, 1-based.
        pocket: usize,
        /// The earlier one it is close to, 1-based.
        other: usize,
    },
    /// Two pockets hold the same tool.
    #[error("Pocket {pocket} holds T{tool} like pocket {other}.")]
    SameTool {
        /// The later pocket, 1-based.
        pocket: usize,
        /// The earlier one, 1-based.
        other: usize,
        /// The tool.
        tool: u32,
    },
    /// The job uses a tool that no pocket holds.
    #[error("T{tool} is in no pocket of the magazine.")]
    NoPocket {
        /// The tool.
        tool: u32,
    },
}

fn inside(travel: &MachineTravel, p: MachineXy) -> bool {
    (travel.min[0] - 1e-9..=travel.max[0] + 1e-9).contains(&p.x())
        && (travel.min[1] - 1e-9..=travel.max[1] + 1e-9).contains(&p.y())
}

impl ChangerSetup {
    /// The pocket that holds `tool`.
    #[must_use]
    pub fn pocket_of(&self, tool: u32) -> Option<(usize, &Pocket)> {
        self.pockets
            .iter()
            .enumerate()
            .find(|(_, p)| p.tool == tool)
    }

    /// The description as a sensor change, which the writer uses for the reference run of the
    /// first tool and the measuring steps (the same moves as scenario C).
    #[must_use]
    pub fn as_sensor_setup(&self) -> ChangeSetup {
        ChangeSetup {
            safe_z: self.safe_z,
            change_at: None,
            spin_down: self.spin_down,
            measure: Measure::Sensor {
                at: self.sensor.at,
                top: self.sensor.top,
            },
            probe_feed: self.probe_feed,
            max_probe_travel: self.max_probe_travel,
            route: self.route.clone(),
        }
    }

    /// The changer with the safe Z raised to `z`; the probe may go as far further down, so it
    /// still reaches the sensor. A `z` that is not higher changes nothing.
    #[must_use]
    pub fn with_safe_z(&self, z: MachineZ) -> Self {
        let by = z.get() - self.safe_z.get();
        if by <= 0.0 {
            return self.clone();
        }
        Self {
            safe_z: z,
            max_probe_travel: Length::from_mm(self.max_probe_travel.as_mm() + by),
            ..self.clone()
        }
    }

    /// The safe Z a change raised to `z` is written at: `z` held to the Z travel's top `z_top` (the
    /// writer's own limit), `None` unless that is higher than the changer's own safe Z. The plan
    /// of the direct write and the job data of a canonical job both ask this, so they agree.
    #[must_use]
    pub fn raised_safe_z(&self, z: MachineZ, z_top: MachineZ) -> Option<MachineZ> {
        let held = MachineZ::new(z.get().min(z_top.get()))?;
        (held.get() > self.safe_z.get()).then_some(held)
    }

    /// The changer against the machine's `travel`.
    ///
    /// # Errors
    /// The first [`ChangerError`]: the safe Z above the Z travel, a pocket, the sensor or a
    /// waypoint outside the travel, a pick height outside the Z travel or above the safe Z, two
    /// pockets within 1 mm or with one tool, or an unusable probe travel. Nothing is written
    /// from a changer that fails.
    pub fn check(&self, travel: &MachineTravel) -> Result<(), ChangerError> {
        // The safe Z, the sensor, the route and the probe travel are the sensor change's checks.
        self.as_sensor_setup().check(travel, None)?;
        for (i, p) in self.pockets.iter().enumerate() {
            let pocket = i + 1;
            if !inside(travel, p.at) {
                return Err(ChangerError::PocketOutside { pocket });
            }
            let z = p.pick_z.get();
            if z < travel.min[2] - 1e-9 || z > travel.max[2] + 1e-9 || z > self.safe_z.get() + 1e-9
            {
                return Err(ChangerError::PickHeight { pocket });
            }
            for (j, q) in self.pockets.iter().enumerate().take(i) {
                let near = libm::hypot(p.at.x() - q.at.x(), p.at.y() - q.at.y()) < POCKET_GAP_MM;
                if near {
                    return Err(ChangerError::PocketsClose {
                        pocket,
                        other: j + 1,
                    });
                }
                if p.tool == q.tool {
                    return Err(ChangerError::SameTool {
                        pocket,
                        other: j + 1,
                        tool: p.tool,
                    });
                }
            }
        }
        Ok(())
    }

    /// Whether every tool of `tools` has a pocket.
    ///
    /// # Errors
    /// [`ChangerError::NoPocket`] naming the first tool without one.
    pub fn check_tools(&self, tools: &[u32]) -> Result<(), ChangerError> {
        tools
            .iter()
            .find(|t| self.pocket_of(**t).is_none())
            .map_or(Ok(()), |&tool| Err(ChangerError::NoPocket { tool }))
    }

    /// The probe travel the sensor allows: the safe Z down to the sensor's top (the default of
    /// slice 7 with no plate).
    #[must_use]
    pub fn default_probe_travel(safe_z: MachineZ, travel: &MachineTravel) -> Length {
        default_travel(safe_z, travel.min[2], 0.0)
    }
}
