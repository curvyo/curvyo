//! The Machines tab's body fields per family (UX unify 4.3): what each record shows, in order,
//! as plain lines for a built-in.

use curvyo_laser_core::MachineProfile;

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
    }
}

fn on(flag: bool) -> String {
    if flag { "on" } else { "off" }.to_owned()
}

/// The body of a laser machine (UX unify 4.3).
pub(super) fn laser_fields(p: &MachineProfile, builtin: bool) -> Vec<MachineFieldView> {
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
    out.extend(pulse_fields(v, builtin));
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
        field(
            "output",
            "Output",
            curvyo_laser_core::job::name(v.output_format).to_owned(),
            "",
            FieldKind::Text,
            builtin,
        ),
    ]);
    out
}

/// The Focus point mode's pulse (`specs/0118` 35 a, W60 to W62), greyed while Laser mode is off;
/// GRBL is the only laser output.
fn pulse_fields(v: &curvyo_laser_core::ProfileValues, builtin: bool) -> [MachineFieldView; 3] {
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
            })
            .collect(),
    );
    pick
}

/// The body of a CNC machine: the Output pick after the work area (`specs/0161` criterion 84,
/// `ux-notes.md` 22.1), and only the fields its dialect uses (22.2): Change height and the
/// probe on GRBL, the Connector on GRBL and grblHAL. Absent fields keep their values.
pub(super) fn cnc_fields(v: &curvyo_cnc_core::CncValues, builtin: bool) -> Vec<MachineFieldView> {
    use curvyo_cnc_core::OutputFormat;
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
    let grbl = v.output_format == OutputFormat::Grbl;
    out.extend(
        cnc_change_fields(&v.change, builtin)
            .into_iter()
            .filter(|f| grbl || f.key == "spin_up_s"),
    );
    if v.output_format.can_send() {
        // Send's connector (`0161` criterion 19): a record value, no page follows it.
        out.push(field(
            "connector",
            "Connector",
            v.connection.connector_address.clone(),
            "",
            FieldKind::Entry,
            builtin,
        ));
    }
    out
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
                detail: match f {
                    OutputFormat::Grbl | OutputFormat::GrblHal => ".nc",
                    OutputFormat::Mach3 | OutputFormat::Mach4 => ".tap",
                    OutputFormat::LinuxCnc => ".ngc",
                },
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
