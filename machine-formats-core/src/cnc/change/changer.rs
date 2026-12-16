//! The tool changer of a machine (`specs/3q0n` slice 9, ADR qyhc decision 1): its magazine
//! pockets, the drawbar word, the length sensor and the route between them, in machine
//! coordinates, with the check that refuses a changer the machine cannot reach.

use super::setup::{ChangeSetup, MachineXy, MachineZ, Measure};
use crate::units::{DrawbarDwellS, Length, ProbeFeedMmMin, SpinDownS};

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
}
