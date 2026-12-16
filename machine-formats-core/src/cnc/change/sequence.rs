//! The one step list of a tool change (`specs/3q0n` slice 7, ADR 5r7c decision 4): the lines the
//! writer writes, the rows the guide shows and the line the Play bar names are the same steps,
//! each marked Automatic or You by its kind and never by configuration.

use curvyo_document_core::Length;

use crate::change_setup::{ChangeSetup, MachineXy, Measure, StockTop, WorkXy};
use crate::units::{PlateMm, ProbeFeedMmMin, SpinDownS};

/// Who does a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    /// Curvyo or the controller: a row changes on the controller's report only.
    Automatic,
    /// The operator confirms it.
    You,
}

/// The three kinds of `M0` hold of a tool change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldKind {
    /// The change hold: the tool is changed here; its last You row is Measure (Release in A).
    Change,
    /// The measure hold after the probe: its last You row is Release.
    Measure,
    /// The hold after the reference run of scenario C: its Resume is Release.
    Reference,
    /// The changer's first hold: the old tool is out of the holder (slice 9).
    ToolOut,
    /// The changer's second hold: the new tool is in the holder (slice 9).
    ToolIn,
}

/// Whether the sequence is the change of a tool or the reference run before the first cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occasion {
    /// The change to the run's tool.
    Change,
    /// The job's first tool probed on the sensor before the first cut (scenario C).
    Reference,
}

/// A probe line: both its feed and its maximum travel are needed to build one (S7-C8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeLine {
    travel: Length,
    feed: ProbeFeedMmMin,
}

impl ProbeLine {
    /// The probe line down by `travel` at `feed`; `None` for a travel of 0 or less.
    #[must_use]
    pub fn new(travel: Length, feed: ProbeFeedMmMin) -> Option<Self> {
        (travel.as_mm() > 0.0).then_some(Self { travel, feed })
    }

    /// The maximum travel.
    #[must_use]
    pub const fn travel(&self) -> Length {
        self.travel
    }

    /// The feed.
    #[must_use]
    pub const fn feed(&self) -> ProbeFeedMmMin {
        self.feed
    }
}

/// Where the head goes to measure.
#[derive(Debug, Clone, PartialEq)]
pub enum Approach {
    /// `G53 G0 X Y` along the route to a machine position (a plate or the sensor).
    Machine {
        /// The waypoints at the safe Z.
        route: Vec<MachineXy>,
        /// The destination.
        to: MachineXy,
    },
    /// `G0 X Y` in work coordinates above the stock.
    Work(WorkXy),
}

/// One step of a change.
#[derive(Debug, Clone, PartialEq)]
pub enum StepKind {
    /// `M5`.
    SpindleOff,
    /// `G4 P<spin-down>`.
    SpinDown(SpinDownS),
    /// `G53 G0 Z<safe>`.
    RetractSafe,
    /// `G53 G0 X Y` of the change position.
    ToChangeAt(MachineXy),
    /// The comment and `M0`.
    Hold(HoldKind),
    /// The move to the plate, sensor or stock point.
    Approach(Approach),
    /// `G91 G38.2 Z-<travel> F<feed>` and `G90`.
    Probe(ProbeLine),
    /// `G10 L20 P0 Z<plate>`.
    SetWorkZ(PlateMm),
    /// `M3 S<rpm>`.
    SpindleOn,
    /// The spin-up dwell.
    SpinUp,
    /// XY at the safe Z, then Z down to the cut.
    Return,
    /// Row, Automatic: the controller is Idle with an empty queue.
    Stopped,
    /// Row, Automatic: Z is at the safe height.
    ZAtSafe,
    /// Row, Automatic: the head is at the change position.
    AtChangePosition,
    /// Row, Automatic: the probe reported contact.
    ProbeTouched,
    /// Row, Automatic: the work Z is set from the contact.
    WorkZSet,
    /// Row, Automatic: the tool length offset is stored (`reference`: the reference tool's `Z0`).
    LengthStored {
        /// Whether this is the reference tool.
        reference: bool,
    },
    /// Row, You: the spindle is off.
    SpindleIsOff,
    /// Row, You: the motors are held.
    MotorsHeld,
    /// Row, You: the tool is in.
    ToolIn,
    /// Row, You: the probe clip is on the tool.
    ClipOn,
    /// Row, You: the plate is in place.
    PlateInPlace,
    /// Row, You: Z is set (scenario A).
    ZIsSet,
    /// Row, You: Measure, the Resume of the change hold.
    MeasureTool,
    /// Row, You: the probe clip is off.
    ClipOff,
    /// Row, You: Release, the Resume of the last hold.
    Release,
}

/// A step and who does it.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// What it is.
    pub kind: StepKind,
    /// Who does it.
    pub actor: Actor,
}

impl Step {
    fn new(kind: StepKind) -> Self {
        let actor = match kind {
            StepKind::SpindleIsOff
            | StepKind::MotorsHeld
            | StepKind::ToolIn
            | StepKind::ClipOn
            | StepKind::PlateInPlace
            | StepKind::ZIsSet
            | StepKind::MeasureTool
            | StepKind::ClipOff
            | StepKind::Release => Actor::You,
            _ => Actor::Automatic,
        };
        Self { kind, actor }
    }

    /// Whether the step is a row of the guide (reported or confirmed) and no line.
    #[must_use]
    pub fn is_row(&self) -> bool {
        matches!(
            self.kind,
            StepKind::Stopped
                | StepKind::ZAtSafe
                | StepKind::AtChangePosition
                | StepKind::ProbeTouched
                | StepKind::WorkZSet
                | StepKind::LengthStored { .. }
                | StepKind::SpindleIsOff
                | StepKind::MotorsHeld
                | StepKind::ToolIn
                | StepKind::ClipOn
                | StepKind::PlateInPlace
                | StepKind::ZIsSet
                | StepKind::MeasureTool
                | StepKind::ClipOff
                | StepKind::Release
        )
    }
}

/// The steps of one change, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeSequence {
    /// The steps; rows come before the hold they belong to.
    pub steps: Vec<Step>,
}

impl ChangeSequence {
    /// The rows of the hold `index` (0 is the first hold): the row steps before it and after the
    /// hold before it.
    #[must_use]
    pub fn rows_of_hold(&self, index: usize) -> Vec<&Step> {
        let mut seen = 0;
        let mut rows = Vec::new();
        for step in &self.steps {
            if matches!(step.kind, StepKind::Hold(_)) {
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

/// The steps of the change to `run`'s tool (or of the reference run) under `setup`; `stock` gives
/// scenario D its centre.
#[must_use]
pub fn sequence(
    setup: &ChangeSetup,
    occasion: Occasion,
    stock: Option<&StockTop>,
) -> ChangeSequence {
    use StepKind as K;
    let mut k: Vec<StepKind> = Vec::new();
    let probe = ProbeLine::new(setup.max_probe_travel, setup.probe_feed);
    let approach = match setup.measure {
        Measure::None => None,
        Measure::Plate { at, .. } | Measure::Sensor { at, .. } => Some(Approach::Machine {
            route: setup.route.clone(),
            to: at,
        }),
        Measure::OnStock { at, .. } => at
            .or_else(|| stock.map(StockTop::centre))
            .map(Approach::Work),
    };
    let measure = |k: &mut Vec<K>, reference: bool| {
        k.push(K::Hold(if reference {
            HoldKind::Reference
        } else {
            HoldKind::Change
        }));
        if let Some(a) = approach.clone() {
            k.push(K::Approach(a));
        }
        if let Some(p) = probe {
            k.push(K::Probe(p));
        }
    };
    if occasion == Occasion::Reference {
        k.push(K::RetractSafe);
        if let Some(a) = approach.clone() {
            k.push(K::Approach(a));
        }
        if let Some(p) = probe {
            k.push(K::Probe(p));
        }
        k.extend([
            K::RetractSafe,
            K::ProbeTouched,
            K::LengthStored { reference: true },
            K::Release,
        ]);
        k.push(K::Hold(HoldKind::Reference));
        return finish(k);
    }
    k.extend([K::SpindleOff, K::SpinDown(setup.spin_down), K::RetractSafe]);
    if let Some(at) = setup.change_at {
        k.push(K::ToChangeAt(at));
    }
    k.extend([K::Stopped, K::ZAtSafe]);
    if setup.change_at.is_some() {
        k.push(K::AtChangePosition);
    }
    k.extend([K::SpindleIsOff, K::MotorsHeld, K::ToolIn]);
    let clipped = matches!(
        setup.measure,
        Measure::Plate { .. } | Measure::OnStock { .. }
    );
    if clipped {
        k.extend([K::ClipOn, K::PlateInPlace]);
    }
    if setup.measures() {
        k.push(K::MeasureTool);
        measure(&mut k, false);
        if clipped {
            k.push(K::SetWorkZ(plate_of(setup)));
        }
        k.push(K::RetractSafe);
        k.push(K::ProbeTouched);
        if clipped {
            k.extend([K::WorkZSet, K::ClipOff]);
        } else {
            k.push(K::LengthStored { reference: false });
        }
        k.push(K::Release);
        k.push(K::Hold(HoldKind::Measure));
    } else {
        k.extend([K::ZIsSet, K::Release, K::Hold(HoldKind::Change)]);
    }
    k.extend([K::SpindleOn, K::SpinUp, K::Return]);
    finish(k)
}

fn plate_of(setup: &ChangeSetup) -> PlateMm {
    match setup.measure {
        Measure::Plate { thickness, .. } | Measure::OnStock { thickness, .. } => thickness,
        // invariant: a zero thickness is within the plate's range
        _ => PlateMm::new(0.0).unwrap_or_else(|| unreachable!()),
    }
}

fn finish(kinds: Vec<StepKind>) -> ChangeSequence {
    ChangeSequence {
        steps: kinds.into_iter().map(Step::new).collect(),
    }
}
