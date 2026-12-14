//! The one step list of a change through the changer (`specs/3q0n` slice 9, ADR qyhc decision
//! 2): the lines the writer writes, the rows the guide shows and the legs the pane draws are the
//! same steps. Path 1 only: the controller's macro has no steps of ours.

use crate::change_sequence::{HoldKind, ProbeLine};
use crate::change_setup::MachineXy;
use crate::changer_setup::{ChangerSetup, Drawbar, Pocket};
use crate::units::SpinDownS;

/// One step of a change through the changer.
#[derive(Debug, Clone, PartialEq)]
pub enum ChangerStep {
    /// `M5`.
    SpindleOff,
    /// `G4 P<spin-down>`.
    SpinDown(SpinDownS),
    /// `G53 G0 Z<safe>`.
    RetractSafe,
    /// `G53 G0 X Y` of a pocket at the safe Z.
    ToPocket(Pocket),
    /// `G53 G0 Z<pick>`: down into the pocket.
    PickHeight(Pocket),
    /// The drawbar word and its dwell: the tool is let go.
    DrawbarOpen(Drawbar),
    /// `M9` and the dwell: the tool is clamped.
    DrawbarClose(Drawbar),
    /// The comment and `M0`.
    Hold(HoldKind),
    /// `G53 G0 X Y` along the route and to the sensor.
    ToSensor {
        /// The waypoints at the safe Z.
        route: Vec<MachineXy>,
        /// The sensor.
        to: MachineXy,
    },
    /// `G91 G38.2 Z-<travel> F<feed>` and `G90`.
    Probe(ProbeLine),
    /// `G53 G0 X Y` back along the route, last waypoint first.
    BackAlongRoute(Vec<MachineXy>),
    /// `M3 S<rpm>`.
    SpindleOn,
    /// The spin-up dwell.
    SpinUp,
    /// XY at the safe Z, then Z down to the cut.
    Return,
    /// Row, Automatic: the controller is Idle with an empty queue.
    Stopped,
    /// Row, Automatic: the head is at the old tool's pocket.
    AtPocketOut,
    /// Row, You: the tool is out of the holder (Curvyo cannot see it).
    ToolOutOfHolder,
    /// Row, Automatic: the head is at the new tool's pocket.
    AtPocketIn,
    /// Row, You: the tool is in the holder.
    ToolInHolder,
    /// Row, Automatic: the probe reported contact.
    ProbeTouched,
    /// Row, Automatic: the tool length offset is stored.
    LengthStored,
    /// Row, You: Release, the Resume of the last hold.
    Release,
}

impl ChangerStep {
    /// Whether the step is a row of the guide (reported or confirmed) and no line.
    #[must_use]
    pub fn is_row(&self) -> bool {
        matches!(
            self,
            Self::Stopped
                | Self::AtPocketOut
                | Self::ToolOutOfHolder
                | Self::AtPocketIn
                | Self::ToolInHolder
                | Self::ProbeTouched
                | Self::LengthStored
                | Self::Release
        )
    }
}

/// The steps of one change, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangerSequence {
    /// The steps; rows come before the hold they belong to.
    pub steps: Vec<ChangerStep>,
}

impl ChangerSequence {
    /// The rows of the hold `index` (0 is the first): the row steps between the hold before it
    /// and this one.
    #[must_use]
    pub fn rows_of_hold(&self, index: usize) -> Vec<&ChangerStep> {
        let mut seen = 0;
        let mut rows = Vec::new();
        for step in &self.steps {
            if matches!(step, ChangerStep::Hold(_)) {
                if seen == index {
                    return rows;
                }
                seen += 1;
                rows.clear();
            } else if step.is_row() {
                rows.push(step);
            }
        }
        rows
    }
}

/// The steps of the change from `old` (the tool in the spindle, back to its pocket) to `new`
/// (picked, then measured on the sensor) under `setup`.
#[must_use]
pub fn changer_sequence(setup: &ChangerSetup, old: Pocket, new: Pocket) -> ChangerSequence {
    use ChangerStep as S;
    let probe = ProbeLine::new(setup.max_probe_travel, setup.probe_feed);
    let mut steps = vec![
        S::SpindleOff,
        S::SpinDown(setup.spin_down),
        S::RetractSafe,
        S::ToPocket(old),
        S::PickHeight(old),
        S::DrawbarOpen(setup.drawbar),
        S::Stopped,
        S::AtPocketOut,
        S::ToolOutOfHolder,
        S::Hold(HoldKind::ToolOut),
        S::RetractSafe,
        S::ToPocket(new),
        S::PickHeight(new),
        S::DrawbarClose(setup.drawbar),
        S::AtPocketIn,
        S::ToolInHolder,
        S::Hold(HoldKind::ToolIn),
        S::RetractSafe,
        S::ToSensor {
            route: setup.route.clone(),
            to: setup.sensor.at,
        },
    ];
    steps.extend(probe.map(S::Probe));
    steps.extend([
        S::RetractSafe,
        S::ProbeTouched,
        S::LengthStored,
        S::Release,
        S::Hold(HoldKind::Measure),
        S::BackAlongRoute(setup.route.iter().rev().copied().collect()),
        S::SpindleOn,
        S::SpinUp,
        S::Return,
    ]);
    ChangerSequence { steps }
}
