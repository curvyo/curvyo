//! The Machines tab's body fields per family (UX unify 4.3): what each record shows, in order,
//! as plain lines for a built-in.

use curvyo_laser_core::{MachineProfile, ReadField};
use serde::Serialize;

use super::{FieldKind, MachineFieldView};

fn field(
    key: &'static str,
    label: &'static str,
    value: String,
    unit: &'static str,
    kind: FieldKind,
    builtin: bool,
) -> MachineFieldView {
    MachineFieldView {
        key,
        label,
        value,
        unit,
        kind: if builtin { FieldKind::Text } else { kind },
        greyed: None,
        choices: None,
        rows: None,
        state: None,
        locked: None,
    }
}

fn on(flag: bool) -> String {
    if flag { "on" } else { "off" }.to_owned()
}

/// The body of a laser machine (UX unify 4.3).
pub(super) fn laser_fields(
    p: &MachineProfile,
    builtin: bool,
    outputs: bool,
) -> Vec<MachineFieldView> {
    let v = &p.values;
    let n = FieldKind::Number;
    let s = FieldKind::Switch;
    let mut out = vec![
        field(
            "width",
            "Width",
            super::number(p.work_area.width.as_mm()),
            "mm",
            n,
            builtin,
        ),
        field(
            "height",
            "Height",
            super::number(p.work_area.height.as_mm()),
            "mm",
            n,
            builtin,
        ),
        field(
            "origin",
            "Origin",
            v.origin.name().to_owned(),
            "",
            FieldKind::Corner,
            builtin,
        ),
        field(
            "max_feed",
            "Max feed",
            v.max_feed.get().to_string(),
            "mm/min",
            n,
            builtin,
        ),
        field(
            "max_power",
            "Max power",
            v.max_power.get().to_string(),
            "S",
            n,
            builtin,
        ),
        field(
            "default_power",
            "Default power",
            super::number(v.defaults.power.percent()),
            "%",
            n,
            builtin,
        ),
        field(
            "default_speed",
            "Default speed",
            v.defaults.speed.get().to_string(),
            "mm/min",
            n,
            builtin,
        ),
        field("laser_mode", "Laser mode", on(v.laser_mode), "", s, builtin),
    ];
    // The dialect states its own S maximum (Smoothieware 1, Marlin 255): the field shows it, greyed, and
    // keeps the stored number for GRBL, grblHAL and `FluidNC` (ux-notes 9.3).
    if let Some(max) = curvyo_laser_core::job::stated_max(v.output_format)
        && let Some(f) = out.iter_mut().find(|f| f.key == "max_power")
    {
        f.value = max.to_string();
        f.greyed = Some(SET_BY_DIALECT);
    }
    for f in &mut out {
        let read = match f.key {
            "width" | "height" => ReadField::WorkArea,
            "max_power" => ReadField::MaxPower,
            "laser_mode" => ReadField::LaserMode,
            _ => continue,
        };
        f.state = if p.read_from_machine.contains(&read) {
            Some("read")
        } else if p.entered_over_read.contains(&read) {
            Some("entered")
        } else {
            None
        };
    }
    out.extend(pulse_fields(p, builtin));
    out.extend([
        field(
            "motorised_z",
            "Motorised Z axis",
            on(v.motorised_z),
            "",
            s,
            builtin,
        ),
        field("air_assist", "Air assist", on(v.air_assist), "", s, builtin),
        laser_output(v, builtin, outputs),
    ]);
    out
}

/// A laser's Output (`specs/qg91-machine-heads` adrs H14, `bkdk` slice 4): a pick of the five laser dialects on an own
/// machine, "Output GRBL" on a built-in.
fn laser_output(
    v: &curvyo_laser_core::ProfileValues,
    builtin: bool,
    outputs: bool,
) -> MachineFieldView {
    use curvyo_laser_core::OutputFormat;
    let format = v.output_format;
    let name = curvyo_laser_core::job::name;
    if builtin {
        return field(
            "output",
            "Output",
            name(format).to_owned(),
            "",
            FieldKind::Text,
            true,
        );
    }
    let mut pick = field(
        "output",
        "Output",
        format.as_str().to_owned(),
        "",
        FieldKind::Pick,
        false,
    );
    pick.rows = Some(
        OutputFormat::ALL
            .iter()
            .map(|f| laser_pick_row(v, *f, outputs))
            .collect(),
    );
    pick
}

/// The cause of Max power while the dialect states its own maximum.
const SET_BY_DIALECT: &str = "Set by the dialect";

/// The pick row of `format` for a machine of `v`: line 2 names the first thing the dialect cannot
/// write of this machine, `status_full` every one (`specs/bkdk` ux-notes 9.2). The row stays pickable.
fn laser_pick_row(
    v: &curvyo_laser_core::ProfileValues,
    format: curvyo_laser_core::OutputFormat,
    outputs: bool,
) -> super::PickRowView {
    let lacks = curvyo_laser_core::job::format_lacks(v, format, outputs);
    let conflicts: Vec<String> = lacks
        .iter()
        .map(|lack| curvyo_laser_core::job::lack_sentence(format, *lack))
        .collect();
    let untested = (!format.hardware_tested()).then_some(super::UNTESTED_ON_HARDWARE);
    let status = match (untested, lacks.first()) {
        (Some(word), Some(lack)) => Some(format!(
            "{word} · {}",
            curvyo_laser_core::job::lack_short(*lack)
        )),
        (Some(word), None) => Some(word.to_owned()),
        (None, Some(lack)) => Some(curvyo_laser_core::job::lack_short(*lack).to_owned()),
        (None, None) => None,
    };
    super::PickRowView {
        id: format.as_str(),
        name: curvyo_laser_core::job::name(format),
        detail: "",
        status,
        status_full: (!conflicts.is_empty()).then(|| {
            untested.map_or_else(
                || conflicts.join(", "),
                |word| format!("{word}, {}", conflicts.join(", ")),
            )
        }),
        conflicts: if format == v.output_format {
            conflicts
        } else {
            Vec::new()
        },
        selected: format == v.output_format,
    }
}

/// The Focus point mode's pulse (`specs/0118` 35 a, W60 to W62), greyed while Laser mode is off;
/// the pulse is a setting of the machine, whatever its dialect.
fn pulse_fields(p: &MachineProfile, builtin: bool) -> [MachineFieldView; 4] {
    let v = &p.values;
    let (s, n) = (FieldKind::Switch, FieldKind::Number);
    let pulse = |mut f: MachineFieldView| {
        if !v.laser_mode && f.kind != FieldKind::Text {
            f.greyed = Some("Laser mode is off");
        }
        f
    };
    [
        pulse(field(
            "focus_pulse",
            "Focus pulse",
            on(v.focus_pulse.on),
            "",
            s,
            builtin,
        )),
        pulse(field(
            "pulse_power",
            "Pulse power",
            super::number(f64::from(v.focus_pulse.power.get()) / 10.0),
            "%",
            n,
            builtin,
        )),
        pulse(field(
            "pulse_length",
            "Pulse length",
            v.focus_pulse.length.get().to_string(),
            "ms",
            n,
            builtin,
        )),
        // `specs/0140` LP8: the record's Frame power, after Pulse length, greyed as the pulse.
        pulse(field(
            "frame_power",
            "Frame power",
            super::number(f64::from(p.frame_power.get()) / 10.0),
            "%",
            n,
            builtin,
        )),
    ]
}

/// The body of a plotter machine: its Origin and the numbers of an HPGL one; its work areas
/// are the row's own list.
pub(super) fn plotter_fields(
    v: &curvyo_cutter_core::CutterValues,
    builtin: bool,
) -> Vec<MachineFieldView> {
    let mut out = Vec::new();
    let mut origin = field(
        "origin",
        "Origin",
        v.origin.key().to_owned(),
        "",
        FieldKind::Corner,
        builtin,
    );
    origin.choices = Some(
        curvyo_cutter_core::OriginCorner::ALL
            .iter()
            .map(|c| c.key())
            .collect(),
    );
    out.push(origin);
    if !v.output_format.sets_numbers() {
        let n = FieldKind::Number;
        out.push(field(
            "max_speed",
            "Max speed",
            v.max_speed.get().to_string(),
            "mm/s",
            n,
            builtin,
        ));
        // `CutcutGo` writes no Pressure (criterion 85, C39).
        if v.output_format.writes_pressure() {
            out.push(field(
                "default_pressure",
                "Default pressure",
                v.default_pressure.get().to_string(),
                "%",
                n,
                builtin,
            ));
        }
        out.push(field(
            "default_speed",
            "Default speed",
            v.default_speed.get().to_string(),
            "mm/s",
            n,
            builtin,
        ));
    }
    // `specs/0159` criterion 69, UX 22.1 (C36): a GPGL machine's Carriages strip.
    if v.output_format == curvyo_cutter_core::OutputFormat::Gpgl {
        let mut carriages = field(
            "carriages",
            "Carriages",
            v.carriages.to_string(),
            "",
            FieldKind::Strip,
            builtin,
        );
        carriages.choices = Some(vec!["1", "2"]);
        out.push(carriages);
    }
    // `specs/0159` criterion 84, UX 24.1 (C40): a `CutcutGo` machine's Z and margin fields.
    if v.output_format == curvyo_cutter_core::OutputFormat::CutcutGo {
        let c = v.cutcutgo;
        let n = FieldKind::Number;
        for (key, label, value, unit) in [
            (
                "tool_up_z",
                "Tool up Z",
                super::number(c.tool_up_mm()),
                "mm",
            ),
            (
                "tool_down_z",
                "Tool down Z",
                super::number(c.tool_down_mm()),
                "mm",
            ),
            ("z_feed", "Z feed", c.z_feed().to_string(), "mm/min"),
            (
                "left_margin",
                "Left margin",
                super::number(c.left_margin_mm()),
                "mm",
            ),
        ] {
            out.push(field(key, label, value, unit, n, builtin));
        }
    }
    out.push(field(
        "output",
        "Output",
        v.output_format.label().to_owned(),
        "",
        FieldKind::Text,
        builtin,
    ));
    out
}

/// The Tools field of a plotter machine (`specs/0159` criterion 45, `ux-notes.md` 20.5): a switch
/// per tool in its order on a Design Space profile, "On" or "Off" lines on a built-in; `None` on
/// HPGL, which offers none but keeps the list.
pub(super) fn plotter_tools(
    v: &curvyo_cutter_core::CutterValues,
    builtin: bool,
) -> Option<Vec<MachineFieldView>> {
    if !v.output_format.is_design_space() {
        return None;
    }
    let lines = curvyo_cutter_core::Tool::ALL.iter().map(|&tool| {
        let mut f = field(
            tool.key(),
            tool.label(),
            on(v.tools.contains(&tool)),
            "",
            FieldKind::Switch,
            builtin,
        );
        if builtin {
            if v.tools.contains(&tool) { "On" } else { "Off" }.clone_into(&mut f.value);
        }
        f
    });
    Some(lines.collect())
}

/// The body of an embroidery machine; its work areas are the row's own list.
pub(super) fn embroidery_fields(
    v: &curvyo_embroidery_core::EmbroideryValues,
    builtin: bool,
) -> Vec<MachineFieldView> {
    vec![
        field(
            "speed",
            "Speed",
            v.speed.get().to_string(),
            "stitches/min",
            FieldKind::Number,
            builtin,
        ),
        field(
            "max_stitch",
            "Max stitch",
            format!("{:.1} mm", v.max_stitch.mm()),
            "",
            FieldKind::Text,
            builtin,
        ),
        embroidery_output(v.output_format, builtin),
    ]
}

/// An embroidery machine's Output format (`specs/0160` criterion 118, UX 24.1): a pick of the
/// formats with their makers on an own machine, "Output DST" on a built-in.
fn embroidery_output(
    format: curvyo_embroidery_core::OutputFormat,
    builtin: bool,
) -> MachineFieldView {
    if builtin {
        return field(
            "output",
            "Output",
            format.label().to_owned(),
            "",
            FieldKind::Text,
            true,
        );
    }
    let mut pick = field(
        "output",
        "Output",
        format.key().to_owned(),
        "",
        FieldKind::Pick,
        false,
    );
    pick.rows = Some(
        curvyo_embroidery_core::OutputFormat::ALL
            .iter()
            .map(|f| super::PickRowView {
                id: f.key(),
                name: f.label(),
                detail: f.maker(),
                status: None,
                status_full: None,
                conflicts: Vec::new(),
                selected: *f == format,
            })
            .collect(),
    );
    pick
}

/// The body of a CNC machine: the Output pick after the work area (`specs/0161` criterion 84,
/// `ux-notes.md` 22.1), and only the fields its dialect uses (22.2): Change height and the
/// probe on GRBL, the Connector on GRBL and grblHAL. Absent fields keep their values.
pub(super) fn cnc_fields(v: &curvyo_cnc_core::CncValues, builtin: bool) -> Vec<MachineFieldView> {
    let n = FieldKind::Number;
    let mut out = vec![
        field(
            "width",
            "Width",
            super::number(v.work_area.width.as_mm()),
            "mm",
            n,
            builtin,
        ),
        field(
            "height",
            "Height",
            super::number(v.work_area.height.as_mm()),
            "mm",
            n,
            builtin,
        ),
        cnc_output(v.output_format, builtin),
        field(
            "z_travel_mm",
            "Z travel",
            super::number(v.z_travel.as_mm()),
            "mm",
            n,
            builtin,
        ),
        field(
            "spindle_min_rpm",
            "Spindle min",
            v.spindle_min.get().to_string(),
            "rpm",
            n,
            builtin,
        ),
        field(
            "spindle_max_rpm",
            "Spindle max",
            v.spindle_max.get().to_string(),
            "rpm",
            n,
            builtin,
        ),
        field(
            "safe_height_mm",
            "Safe height",
            super::number(v.safe_height.as_mm()),
            "mm",
            n,
            builtin,
        ),
    ];
    // Change height on a manual change, the probe and its fields where the controller reads
    // GRBL's probe words (`specs/t049-cnc-controllers` ux-notes 5, criterion 19).
    let (manual, probe) = (v.output_format.manual_change(), v.output_format.probe());
    // With a description the Set up tab owns the probe: one plain line replaces its fields
    // (`specs/3q0n` S7-C24, UX 11.13); a dialect that ignores the description says so.
    let described = v
        .change_setup
        .as_ref()
        .filter(|_| v.output_format.uses_change_setup());
    out.extend(
        cnc_change_fields(&v.change, builtin)
            .into_iter()
            .filter(|f| match f.key {
                "spin_up_s" => true,
                "change_height_mm" => manual,
                _ => probe && described.is_none(),
            }),
    );
    if let Some(setup) = described {
        let text = FieldKind::Text;
        out.push(field(
            "tool_change",
            "Tool change",
            setup.scenario().label().to_owned(),
            "",
            text,
            true,
        ));
    } else if v.output_format.controller_changes() {
        // LinuxCNC runs its own `M6` and the connector reads the wait (`specs/bkdk` UX 1.2, S1-C31).
        out.push(field(
            "tool_change",
            "Tool change",
            "Controller does this".to_owned(),
            "",
            FieldKind::Text,
            true,
        ));
    } else if !v.output_format.uses_change_setup() {
        out.push(manual_change_field(v.output_format));
    }
    // Send's connector sits in the Connection group (`0161` criterion 100), not among the fields.
    out
}

/// The tool-change line of a dialect that runs no change description: Smoothie and Duet take jobs,
/// the job pauses, he changes the tool and Resume continues (`specs/bkdk` UX 8.2, S3j-C14); the
/// others stay manual with no live link.
fn manual_change_field(format: curvyo_cnc_core::OutputFormat) -> MachineFieldView {
    let (key, label, value) = if format.can_send() {
        ("tool_change", "Tool change", "Manual")
    } else {
        (
            "tool_change_scenarios",
            "Tool change scenarios",
            "Manual only, no live link",
        )
    };
    field(key, label, value.to_owned(), "", FieldKind::Text, true)
}

/// A CNC machine's Output format (`specs/0161` criterion 84, UX 22.1): a pick of the dialects
/// with their extensions on an own machine, "Output GRBL" on a built-in.
fn cnc_output(format: curvyo_cnc_core::OutputFormat, builtin: bool) -> MachineFieldView {
    use curvyo_cnc_core::OutputFormat;
    if builtin {
        return field(
            "output",
            "Output",
            format.label().to_owned(),
            "",
            FieldKind::Text,
            true,
        );
    }
    let mut pick = field(
        "output",
        "Output",
        format.key().to_owned(),
        "",
        FieldKind::Pick,
        false,
    );
    pick.rows = Some(
        OutputFormat::ALL
            .iter()
            .map(|f| super::PickRowView {
                id: f.key(),
                name: f.label(),
                detail: f.pick_detail(),
                status: (!f.hardware_tested()).then(|| super::UNTESTED_ON_HARDWARE.to_owned()),
                status_full: None,
                conflicts: Vec::new(),
                selected: *f == format,
            })
            .collect(),
    );
    pick
}

/// A CNC machine's tool change fields after Safe height (`specs/0161` criteria 75, 76,
/// `ux-notes.md` 21.4): Change height, Spin-up and Probe, and while Probe is on its Plate,
/// Distance and Probe feed; on a built-in plain lines ("Probe Off").
fn cnc_change_fields(c: &curvyo_cnc_core::ToolChange, builtin: bool) -> Vec<MachineFieldView> {
    let n = FieldKind::Number;
    let mut out = vec![
        field(
            "change_height_mm",
            "Change height",
            super::number(c.change_height.as_mm()),
            "mm",
            n,
            builtin,
        ),
        field(
            "spin_up_s",
            "Spin-up",
            super::number(c.spin_up.get()),
            "s",
            n,
            builtin,
        ),
    ];
    let mut probe = field(
        "probe",
        "Probe",
        on(c.probe),
        "",
        FieldKind::Switch,
        builtin,
    );
    if builtin {
        if c.probe { "On" } else { "Off" }.clone_into(&mut probe.value);
    }
    out.push(probe);
    if c.probe {
        out.extend([
            field(
                "probe_plate_mm",
                "Plate",
                super::number(c.plate.get()),
                "mm",
                n,
                builtin,
            ),
            field(
                "probe_distance_mm",
                "Distance",
                super::number(c.probe_distance.as_mm()),
                "mm",
                n,
                builtin,
            ),
            field(
                "probe_feed_mm_min",
                "Probe feed",
                super::number(c.probe_feed.get()),
                "mm/min",
                n,
                builtin,
            ),
        ]);
    }
    out
}

/// One value of the Motion group with the state line under it (`specs/0174` UX 1.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MotionValue {
    /// The key `set_machine_value` takes (`rapid_x`, `acceleration_y`, ...).
    pub key: &'static str,
    /// The number as the field shows it.
    pub value: String,
    /// `read`, `entered`, `default` or `max_feed`; empty on a built-in.
    pub state: &'static str,
}

/// The Motion group: Rapid X and Y in mm/min, Acceleration X and Y in mm/s².
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MotionView {
    /// Rapid X, Rapid Y.
    pub rapid: [MotionValue; 2],
    /// Acceleration X, Acceleration Y.
    pub acceleration: [MotionValue; 2],
}

/// The Motion group of a laser: each value is `read` (the last Read from machine set it),
/// `entered` (a number was typed), or the default (`max_feed` for Rapid, 2000 for Acceleration).
pub(super) fn motion_view(p: &MachineProfile, builtin: bool) -> MotionView {
    let v = &p.values;
    let state = |field: ReadField, set: bool, default: &'static str| -> &'static str {
        if builtin {
            ""
        } else if p.read_from_machine.contains(&field) {
            "read"
        } else if set {
            "entered"
        } else {
            default
        }
    };
    let item = |key, value: u32, field, set, default| MotionValue {
        key,
        value: value.to_string(),
        state: state(field, set, default),
    };
    MotionView {
        rapid: [
            item(
                "rapid_x",
                v.rapid_x_or_max().get(),
                ReadField::RapidX,
                v.rapid_x.is_some(),
                "max_feed",
            ),
            item(
                "rapid_y",
                v.rapid_y_or_max().get(),
                ReadField::RapidY,
                v.rapid_y.is_some(),
                "max_feed",
            ),
        ],
        acceleration: [
            item(
                "acceleration_x",
                v.acceleration_x_or_default().get(),
                ReadField::AccelerationX,
                v.acceleration_x.is_some(),
                "default",
            ),
            item(
                "acceleration_y",
                v.acceleration_y_or_default().get(),
                ReadField::AccelerationY,
                v.acceleration_y.is_some(),
                "default",
            ),
        ],
    }
}
