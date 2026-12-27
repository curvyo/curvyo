//! The pair between a CNC profile's values and the `spindle` section of the machine config
//! (`specs/bkdk-canonical-machine-interface` S1b-C1, ADR x7wr decision 7), lossless on the values
//! the section holds.

use curvyo_document_core::Length;
use machine_formats_core::gcode::{
    ChangeDescription, Changer, ChangerPath as FmPath, Coord, Drawbar as FmDrawbar,
    DrawbarWord as FmWord, MachineConfig, Measure, PauseProbe, Pocket as FmPocket,
    Sensor as FmSensor, SpindleSection, WorkXy as FmWorkXy, Xy,
};
use machine_formats_core::units::{ChangeHeightMm, ProbeDistance};

use crate::change_setup::{ChangeSetup, MachineXy, MachineZ, Measure as SetupMeasure, WorkXy};
use crate::changer_setup::{ChangerPath, ChangerSetup, Drawbar, DrawbarWord, Pocket, Sensor};
use crate::gcode::OutputFormat;
use crate::profile::CncValues;
use crate::tool_change::ToolChange;

// invariant (every helper below): a profile's positions and travels are finite, because the
// stored readers (`read_setup`, `read_changer`) and `MachineXy::new` refuse any other number.
fn coord(mm: f64) -> Coord {
    Coord::new(mm).unwrap_or_else(|| unreachable!())
}

fn xy(p: MachineXy) -> Xy {
    Xy::new(p.x(), p.y()).unwrap_or_else(|| unreachable!())
}

fn work_xy(p: WorkXy) -> FmWorkXy {
    FmWorkXy::new(p.x(), p.y()).unwrap_or_else(|| unreachable!())
}

fn machine_xy(p: Xy) -> MachineXy {
    MachineXy::new(p.x.get(), p.y.get()).unwrap_or_else(|| unreachable!())
}

fn machine_z(c: Coord) -> MachineZ {
    MachineZ::new(c.get()).unwrap_or_else(|| unreachable!())
}

fn description_of(setup: &ChangeSetup) -> ChangeDescription {
    let measure = match setup.measure {
        SetupMeasure::None => Measure::None,
        SetupMeasure::Plate { at, thickness } => Measure::Plate {
            at_mm: xy(at),
            thickness_mm: thickness,
        },
        SetupMeasure::Sensor { at, top } => Measure::Sensor {
            at_mm: xy(at),
            top_z_mm: coord(top.get()),
        },
        SetupMeasure::OnStock { at, thickness } => Measure::PlateOnStock {
            at_mm: at.map(work_xy),
            thickness_mm: thickness,
        },
    };
    ChangeDescription {
        safe_z_mm: coord(setup.safe_z.get()),
        change_at_mm: setup.change_at.map(xy),
        spin_down_s: setup.spin_down,
        measure,
        probe_feed_mm_min: setup.probe_feed,
        max_probe_travel_mm: coord(setup.max_probe_travel.as_mm()),
        route_mm: setup.route.iter().copied().map(xy).collect(),
    }
}

fn setup_of(description: &ChangeDescription) -> ChangeSetup {
    let work = |p: FmWorkXy| WorkXy::new(p.x.get(), p.y.get()).unwrap_or_else(|| unreachable!());
    let measure = match description.measure {
        Measure::None => SetupMeasure::None,
        Measure::Plate {
            at_mm,
            thickness_mm,
        } => SetupMeasure::Plate {
            at: machine_xy(at_mm),
            thickness: thickness_mm,
        },
        Measure::Sensor { at_mm, top_z_mm } => SetupMeasure::Sensor {
            at: machine_xy(at_mm),
            top: machine_z(top_z_mm),
        },
        Measure::PlateOnStock {
            at_mm,
            thickness_mm,
        } => SetupMeasure::OnStock {
            at: at_mm.map(work),
            thickness: thickness_mm,
        },
    };
    ChangeSetup {
        safe_z: machine_z(description.safe_z_mm),
        change_at: description.change_at_mm.map(machine_xy),
        spin_down: description.spin_down_s,
        measure,
        probe_feed: description.probe_feed_mm_min,
        max_probe_travel: Length::from_mm(description.max_probe_travel_mm.get()),
        route: description
            .route_mm
            .iter()
            .copied()
            .map(machine_xy)
            .collect(),
    }
}

fn changer_of(changer: &ChangerSetup) -> Changer {
    Changer {
        path: match changer.path {
            ChangerPath::Written => FmPath::Written,
            ChangerPath::ControllerMacro => FmPath::ControllerMacro,
        },
        pockets: changer
            .pockets
            .iter()
            .map(|p| FmPocket {
                tool: p.tool,
                at_mm: xy(p.at),
                pick_z_mm: coord(p.pick_z.get()),
            })
            .collect(),
        drawbar: FmDrawbar {
            word: match changer.drawbar.word {
                DrawbarWord::Mist => FmWord::M7,
                DrawbarWord::Flood => FmWord::M8,
            },
            dwell_s: changer.drawbar.dwell,
        },
        sensor: FmSensor {
            at_mm: xy(changer.sensor.at),
            top_z_mm: coord(changer.sensor.top.get()),
        },
        safe_z_mm: coord(changer.safe_z.get()),
        spin_down_s: changer.spin_down,
        probe_feed_mm_min: changer.probe_feed,
        max_probe_travel_mm: coord(changer.max_probe_travel.as_mm()),
        route_mm: changer.route.iter().copied().map(xy).collect(),
    }
}

fn changer_setup_of(changer: &Changer) -> ChangerSetup {
    ChangerSetup {
        path: match changer.path {
            FmPath::Written => ChangerPath::Written,
            FmPath::ControllerMacro => ChangerPath::ControllerMacro,
        },
        pockets: changer
            .pockets
            .iter()
            .map(|p| Pocket {
                tool: p.tool,
                at: machine_xy(p.at_mm),
                pick_z: machine_z(p.pick_z_mm),
            })
            .collect(),
        drawbar: Drawbar {
            word: match changer.drawbar.word {
                FmWord::M7 => DrawbarWord::Mist,
                FmWord::M8 => DrawbarWord::Flood,
            },
            dwell: changer.drawbar.dwell_s,
        },
        sensor: Sensor {
            at: machine_xy(changer.sensor.at_mm),
            top: machine_z(changer.sensor.top_z_mm),
        },
        safe_z: machine_z(changer.safe_z_mm),
        spin_down: changer.spin_down_s,
        probe_feed: changer.probe_feed_mm_min,
        max_probe_travel: Length::from_mm(changer.max_probe_travel_mm.get()),
        route: changer.route_mm.iter().copied().map(machine_xy).collect(),
    }
}

/// The config of `values`: its `spindle` section holds the dialect, the header and footer lines,
/// the tool-change description, the manual pause's probe fields, the change height and spin-up and the changer; `laser` is
/// absent, because a CNC profile never fills the laser's section.
#[must_use]
pub fn config_from_profile(values: &CncValues) -> MachineConfig {
    let mut section = SpindleSection::new(values.output_format.dialect());
    section.header.clone_from(&values.program.header);
    section.footer.clone_from(&values.program.footer);
    section.change = values.change_setup.as_ref().map(description_of);
    let change = &values.change;
    // A distance outside 1 to 1 000 mm is no valid profile (`ToolChange::is_valid`); it is held at
    // the nearest bound, as `ToolChange::clamped` does. `ProbeDistance` rounds to micrometres, so
    // the pair is lossless for a distance on that grid.
    section.probe = PauseProbe {
        on: change.probe,
        plate_mm: change.plate,
        feed_mm_min: change.probe_feed,
        distance_mm: ProbeDistance::new(
            change
                .probe_distance
                .as_mm()
                .clamp(ProbeDistance::MIN, ProbeDistance::MAX),
        )
        .unwrap_or_else(|| unreachable!()),
    };
    // The change height is held within 0.5 to 1 000 mm as the probe distance is; a valid profile
    // keeps it from its safe height to its Z travel, so the pair is lossless on the micrometre grid.
    section.change_height_mm = ChangeHeightMm::new(
        change
            .change_height
            .as_mm()
            .clamp(ChangeHeightMm::MIN, ChangeHeightMm::MAX),
    )
    .unwrap_or_else(|| unreachable!());
    section.spin_up_s = change.spin_up;
    section.changer = values.changer.as_deref().map(changer_of);
    MachineConfig {
        spindle: Some(section),
        laser: None,
        outputs: Vec::new(),
    }
}

/// `values` with the fields of `config`'s `spindle` section written into them: the output format,
/// the program lines, the description, the probe fields, the change height, the spin-up and the changer. A config without a
/// `spindle` section leaves them as they are; the laser's section is never read.
#[must_use]
pub fn profile_with_config(values: &CncValues, config: &MachineConfig) -> CncValues {
    let Some(section) = &config.spindle else {
        return values.clone();
    };
    let mut out = values.clone();
    // invariant: every dialect key of the formats crate is the key of one output format; a key
    // added there without one here is "needs a newer Curvyo" (C18), refused before this pair
    out.output_format = OutputFormat::ALL
        .into_iter()
        .find(|format| format.dialect() == section.dialect)
        .unwrap_or_else(|| unreachable!());
    out.program.header.clone_from(&section.header);
    out.program.footer.clone_from(&section.footer);
    out.change_setup = section.change.as_ref().map(setup_of);
    out.change = ToolChange {
        probe: section.probe.on,
        plate: section.probe.plate_mm,
        probe_feed: section.probe.feed_mm_min,
        probe_distance: Length::from_mm(section.probe.distance_mm.get()),
        change_height: Length::from_mm(section.change_height_mm.get()),
        spin_up: section.spin_up_s,
    };
    out.changer = section
        .changer
        .as_ref()
        .map(|c| Box::new(changer_setup_of(c)));
    out
}
