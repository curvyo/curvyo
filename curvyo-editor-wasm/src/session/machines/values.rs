//! The typed text of a Machines-tab field read into a family's record values, with the field
//! message of a refused value and the notice of a clamped one.

use curvyo_document_core::{DocumentSize, Length};
use curvyo_laser_core::{
    MachineProfile, OriginCorner, ReadField, ReadValues, clamp_default_power, clamp_default_speed,
    clamp_power, clamp_work_area, edit_max_feed,
};

/// The typed number of `text`, thousands commas allowed.
fn typed(text: &str) -> Result<f64, String> {
    text.trim()
        .replace(',', "")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| "Enter a number.".to_owned())
}

/// A whole typed number.
pub(super) fn whole(text: &str) -> Result<u64, String> {
    let n = typed(text)?;
    if n.fract() != 0.0 || n < 0.0 {
        return Err("Enter a whole number.".to_owned());
    }
    // invariant: a whole, non-negative, finite number checked above
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok(n as u64)
}

/// A work area side typed into `side` of `area`.
fn work_side(area: DocumentSize, side: &str, text: &str) -> Result<DocumentSize, String> {
    let mm = Length::from_mm(typed(text)?);
    Ok(match side {
        "width" => DocumentSize::new(mm, area.height),
        _ => DocumentSize::new(area.width, mm),
    })
}

/// The head, add-on, Output and Program edits of a laser's values (`specs/qg91-machine-heads`;
/// Output is GRBL or grblHAL, adrs H14; the lines, ADR hg07) and the notice of a cut; `None` for
/// another key.
fn edit_equipment(
    v: &mut curvyo_laser_core::ProfileValues,
    key: &str,
    text: &str,
) -> Option<Result<Option<String>, String>> {
    if let Some(edit) = super::program::edit_program(&mut v.program, key, text) {
        return Some(Ok(edit.notice));
    }
    if let Some(edit) = super::heads::edit_heads(&mut v.heads, key, text) {
        return Some(edit.map(|()| None));
    }
    if let Some(edit) = super::addons::edit_addons(&mut v.addons, key, text) {
        return Some(edit.map(|()| None));
    }
    (key == "output").then(|| {
        v.output_format = curvyo_laser_core::OutputFormat::parse(text).ok_or_else(String::new)?;
        Ok(None)
    })
}

/// The laser record `p` with `key` set from `text`, and the notice of a clamped value.
pub(super) fn edit_laser(
    mut p: MachineProfile,
    key: &str,
    text: &str,
) -> Result<(MachineProfile, Option<String>), String> {
    if let Some(edit) = edit_equipment(&mut p.values, key, text) {
        return Ok((p, edit?));
    }
    let v = &mut p.values;
    let notice = match key {
        "width" | "height" => {
            let area = clamp_work_area(work_side(p.work_area, key, text)?);
            p.work_area = area.value;
            area.notice
        }
        "origin" => {
            v.origin = OriginCorner::from_name(text).ok_or_else(String::new)?;
            None
        }
        "max_feed" => edit_max_feed(v, typed(text)?).ok_or_else(String::new)?,
        "max_power" => {
            let limited = clamp_power(typed(text)?).ok_or_else(String::new)?;
            v.max_power = limited.value;
            limited.notice
        }
        "default_power" => {
            let limited = clamp_default_power(typed(text)?).ok_or_else(String::new)?;
            v.defaults.power = limited.value;
            limited.notice
        }
        "default_speed" => {
            let limited = clamp_default_speed(typed(text)?, v.max_feed).ok_or_else(String::new)?;
            v.defaults.speed = limited.value;
            limited.notice
        }
        "laser_mode" => {
            v.laser_mode = text == "on";
            None
        }
        "motorised_z" => {
            v.motorised_z = text == "on";
            None
        }
        "air_assist" => {
            v.air_assist = text == "on";
            None
        }

        "focus_pulse" => {
            v.focus_pulse.on = text == "on";
            None
        }
        "pulse_power" => {
            let limited =
                curvyo_laser_core::clamp_pulse_power(typed(text)?).ok_or_else(String::new)?;
            v.focus_pulse.power = limited.value;
            limited.notice
        }
        "pulse_length" => {
            let limited =
                curvyo_laser_core::clamp_pulse_length(typed(text)?).ok_or_else(String::new)?;
            v.focus_pulse.length = limited.value;
            limited.notice
        }
        // Use machine size (`specs/0131` criterion 2 in the Machines tab): "W×H" in mm.
        "work_area" => {
            let (w, h) = text.split_once('x').ok_or_else(String::new)?;
            let area = clamp_work_area(DocumentSize::new(
                Length::from_mm(typed(w)?),
                Length::from_mm(typed(h)?),
            ));
            p.work_area = area.value;
            area.notice
        }
        "rapid_x" | "rapid_y" => {
            let limited = curvyo_laser_core::clamp_rapid(typed(text)?).ok_or_else(String::new)?;
            *(if key == "rapid_x" {
                &mut v.rapid_x
            } else {
                &mut v.rapid_y
            }) = Some(limited.value);
            limited.notice
        }
        "acceleration_x" | "acceleration_y" => {
            let limited =
                curvyo_laser_core::clamp_acceleration(typed(text)?).ok_or_else(String::new)?;
            let slot = if key == "acceleration_x" {
                &mut v.acceleration_x
            } else {
                &mut v.acceleration_y
            };
            *slot = Some(limited.value);
            limited.notice
        }
        // Read from machine (`specs/0174`): the controller's numbers as JSON, taken by core.
        "read_from_machine" => {
            let read: ReadValues = serde_json::from_str(text).map_err(|_| String::new())?;
            curvyo_laser_core::take_read(&mut p, &read);
            return Ok((p, None));
        }
        _ => return Err(String::new()),
    };
    if let Some(field) = hand_field(key) {
        p.entered_by_hand(field);
    }
    Ok((p, notice))
}

/// The read field a hand edit of `key` makes entered by hand.
fn hand_field(key: &str) -> Option<ReadField> {
    Some(match key {
        "rapid_x" => ReadField::RapidX,
        "rapid_y" => ReadField::RapidY,
        "acceleration_x" => ReadField::AccelerationX,
        "acceleration_y" => ReadField::AccelerationY,
        "laser_mode" => ReadField::LaserMode,
        "max_power" => ReadField::MaxPower,
        "width" | "height" | "work_area" => ReadField::WorkArea,
        _ => return None,
    })
}

/// The work areas `areas` with the edit `key` applied (lead decision 2026-11-28): `area_add`
/// appends a copy of the last area under a new name, `area.<i>.delete` removes area `i`, and
/// `area.<i>.name`, `.width`, `.height` set it from `text`. `None` for a key of another field.
fn edit_areas(
    areas: &mut Vec<curvyo_library_core::NamedArea>,
    key: &str,
    text: &str,
) -> Option<Result<(), String>> {
    use curvyo_library_core::{MAX_WORK_AREAS, NamedArea, next_area_name, valid_area_name};
    if key == "area_add" {
        if areas.len() >= MAX_WORK_AREAS {
            return Some(Err(format!(
                "A machine has at most {MAX_WORK_AREAS} work areas."
            )));
        }
        let name = next_area_name(areas);
        let area = areas.last()?.area;
        areas.push(NamedArea { name, area });
        return Some(Ok(()));
    }
    let rest = key.strip_prefix("area.")?;
    let (index, field) = rest.split_once('.')?;
    let index: usize = index.parse().ok()?;
    let Some(entry) = areas.get_mut(index) else {
        return Some(Err(String::new()));
    };
    Some(match field {
        "name" => {
            let name = text.trim();
            if valid_area_name(name) {
                name.clone_into(&mut entry.name);
                Ok(())
            } else {
                Err("A name is 1 to 60 characters.".to_owned())
            }
        }
        "width" | "height" => typed(text).and_then(|mm| {
            let (w, h) = (entry.area.width_mm(), entry.area.height_mm());
            let (w, h) = if field == "width" { (mm, h) } else { (w, mm) };
            curvyo_library_core::WorkArea::from_mm(w, h)
                .map(|a| entry.area = a)
                .ok_or_else(|| {
                    format!(
                        "{} is 10 to 10,000 mm.",
                        if field == "width" { "Width" } else { "Height" }
                    )
                })
        }),
        "delete" if areas.len() > 1 => {
            areas.remove(index);
            Ok(())
        }
        "delete" => Err("A machine keeps at least one work area.".to_owned()),
        _ => Err(String::new()),
    })
}

/// The embroidery values `v` with `key` set from `text`: a work-area edit or the speed.
pub(super) fn edit_embroidery(
    mut v: curvyo_embroidery_core::EmbroideryValues,
    key: &str,
    text: &str,
) -> Result<curvyo_embroidery_core::EmbroideryValues, String> {
    if let Some(edit) = edit_areas(&mut v.work_areas, key, text) {
        edit?;
        return Ok(v);
    }
    // `specs/0160` criterion 118: the machine's Output format.
    if key == "output" {
        v.output_format =
            curvyo_embroidery_core::OutputFormat::parse(text).ok_or_else(String::new)?;
        return Ok(v);
    }
    v.speed = whole(text)
        .ok()
        .and_then(curvyo_embroidery_core::StitchesPerMin::new)
        .filter(|_| key == "speed")
        .ok_or_else(|| super::super::embroidery::commands::SPEED_MESSAGE.to_owned())?;
    Ok(v)
}

/// The plotter values `v` with `key` set from `text`.
pub(super) fn edit_plotter(
    mut v: curvyo_cutter_core::CutterValues,
    key: &str,
    text: &str,
) -> Result<curvyo_cutter_core::CutterValues, String> {
    use curvyo_cutter_core::{OriginCorner, PressurePct, SpeedMmS};
    if let Some(edit) = edit_areas(&mut v.work_areas, key, text) {
        edit?;
        return Ok(v);
    }
    if key == "origin" {
        v.origin = OriginCorner::parse(text).ok_or_else(String::new)?;
        return Ok(v);
    }
    // A GPGL machine's Carriages (criterion 69): 1 or 2.
    if key == "carriages" {
        v.carriages = match text {
            "1" => 1,
            "2" => 2,
            _ => return Err(String::new()),
        };
        return Ok(v);
    }
    // A `CutcutGo` machine's Z and margin fields (`specs/0159` criterion 84, UX 24.1).
    if let Some(edit) = edit_cutcutgo(&mut v, key, text) {
        edit?;
        return Ok(v);
    }
    // A Tools switch (criterion 45): the list stays in its order, each tool once.
    if let Some(tool) = curvyo_cutter_core::Tool::parse(key) {
        v.tools.retain(|t| *t != tool);
        match text {
            "on" => v.tools.push(tool),
            "off" => {}
            _ => return Err(String::new()),
        }
        v.tools.sort_unstable();
        return Ok(v);
    }
    let n = whole(text)?;
    match key {
        "default_pressure" => {
            v.default_pressure =
                PressurePct::new(n).ok_or_else(|| "Pressure is 1 to 100 %.".to_owned())?;
        }
        "default_speed" => {
            v.default_speed = SpeedMmS::new(n)
                .filter(|s| *s <= v.max_speed)
                .ok_or_else(|| format!("Speed is 1 to {} mm/s.", v.max_speed.get()))?;
        }
        "max_speed" => {
            v.max_speed = SpeedMmS::new(n)
                .ok_or_else(|| format!("Speed is 1 to {} mm/s.", SpeedMmS::LIMIT))?;
            v.default_speed = v.default_speed.min(v.max_speed);
        }
        _ => return Err(String::new()),
    }
    Ok(v)
}

/// `v`'s `CutcutGo` field `key` set from `text`; `None` for another key.
fn edit_cutcutgo(
    v: &mut curvyo_cutter_core::CutterValues,
    key: &str,
    text: &str,
) -> Option<Result<(), String>> {
    use curvyo_cutter_core::CutcutgoSettings as Z;
    let c = v.cutcutgo;
    let (mut up, mut down, mut feed, mut margin) = (
        c.tool_up_mm(),
        c.tool_down_mm(),
        u64::from(c.z_feed()),
        c.left_margin_mm(),
    );
    let (lo, hi) = Z::Z_RANGE_MM;
    let read = || -> Result<(), String> {
        match key {
            "tool_up_z" | "tool_down_z" => {
                let mm = typed(text)?;
                if !(lo..=hi).contains(&mm) {
                    return Err(format!("Z is {lo} to {hi} mm."));
                }
                if key == "tool_up_z" {
                    up = mm;
                } else {
                    down = mm;
                }
            }
            "z_feed" => {
                feed = whole(text)?;
                if !(1..=u64::from(Z::MAX_Z_FEED)).contains(&feed) {
                    return Err(format!("Z feed is 1 to {} mm/min.", Z::MAX_Z_FEED));
                }
            }
            _ => {
                margin = typed(text)?;
                if !(0.0..=Z::MAX_MARGIN_MM).contains(&margin) {
                    return Err("Left margin is 0 to 100 mm.".to_owned());
                }
            }
        }
        v.cutcutgo = Z::new(up, down, feed, margin)
            .ok_or_else(|| "Tool down Z is below Tool up Z.".to_owned())?;
        Ok(())
    };
    matches!(key, "tool_up_z" | "tool_down_z" | "z_feed" | "left_margin").then(read)
}

/// `rpm` with thousands commas: 24000 as "24,000".
fn grouped_rpm(rpm: curvyo_cnc_core::Rpm) -> String {
    curvyo_cnc_core::grouped(rpm.get())
}

/// The values `v` with the spindle minimum and maximum set from the typed texts that are given
/// (`specs/hhhm-cnc-materials` criterion 10): the minimum 0 to 100,000, the maximum 1 to 100,000,
/// the minimum at most the maximum (equal is accepted). Nothing is clamped.
fn spindle_range(
    mut v: curvyo_cnc_core::CncValues,
    min: Option<&str>,
    max: Option<&str>,
) -> Result<curvyo_cnc_core::CncValues, String> {
    use curvyo_cnc_core::Rpm;
    let min = min
        .map(|t| {
            whole(t)
                .ok()
                .and_then(Rpm::new)
                .ok_or("Spindle min is 0 to 100,000 rpm.".to_owned())
        })
        .transpose()?;
    let max = max
        .map(|t| {
            whole(t)
                .ok()
                .and_then(Rpm::new)
                .filter(|r| r.get() >= 1)
                .ok_or("Spindle max is 1 to 100,000 rpm.".to_owned())
        })
        .transpose()?;
    let (min, max) = (min.unwrap_or(v.spindle_min), max.unwrap_or(v.spindle_max));
    if min > max {
        return Err(format!(
            "Spindle min is at most max ({} rpm).",
            grouped_rpm(max)
        ));
    }
    (v.spindle_min, v.spindle_max) = (min, max);
    Ok(v)
}

/// The CNC values `v` with `key` set from `text`.
pub(super) fn edit_cnc(
    mut v: curvyo_cnc_core::CncValues,
    key: &str,
    text: &str,
) -> Result<curvyo_cnc_core::CncValues, String> {
    // `specs/0161` criterion 84: the machine's dialect.
    if key == "output" {
        v.output_format = curvyo_cnc_core::OutputFormat::parse(text).ok_or_else(String::new)?;
        return Ok(v);
    }
    // The pair commit of the range editor (`specs/hhhm-cnc-materials` UX 3.1.3, 6): "min:max".
    if key == "spindle_range_rpm" {
        let (min, max) = text.split_once(':').ok_or("Enter two numbers.")?;
        return spindle_range(v, Some(min), Some(max));
    }
    // The tool-change description of the Set up tab (`specs/3q0n` slice 7): the stored JSON; the
    // session checked it against the controller's travel before it got here.
    if key == "tool_change" {
        v.change_setup = Some(
            super::super::machine_pane::read_change_text(text)
                .ok_or("The description does not read.")?,
        );
        return Ok(v);
    }
    // The tool changer of the Set up tab (`specs/3q0n` slice 9): the stored JSON, or `null`.
    if key == "changer" {
        v.changer = super::super::machine_pane::read_changer_text(text)
            .map_err(|()| "The changer does not read.")?
            .map(Box::new);
        return Ok(v);
    }
    // The header and footer lines (ADR hg07): text, not a number.
    if super::program::edit_program(&mut v.program, key, text).is_some() {
        return Ok(v);
    }
    let n = if matches!(key, "connector" | "probe") {
        0.0
    } else {
        typed(text)?
    };
    if let Some(change) = edit_cnc_change(&v, key, text, n)? {
        v.change = change;
        return Ok(v);
    }
    match key {
        "width" | "height" => {
            if !(10.0..=10_000.0).contains(&n) {
                return Err(format!(
                    "{} is 10 to 10,000 mm.",
                    if key == "width" { "Width" } else { "Height" }
                ));
            }
            v.work_area = work_side(v.work_area, key, text)?;
        }
        "z_travel_mm" => {
            if !(1.0..=1_000.0).contains(&n) {
                return Err("Z travel is 1 to 1,000 mm.".to_owned());
            }
            v.z_travel = Length::from_mm(n);
            if v.safe_height.as_mm() > n {
                v.safe_height = Length::from_mm(n);
            }
            v.change = v.change.clamped(v.safe_height, v.z_travel);
        }
        "spindle_min_rpm" => v = spindle_range(v, Some(text), None)?,
        "spindle_max_rpm" => v = spindle_range(v, None, Some(text))?,
        "connector" => {
            let address = text.trim();
            let limit = curvyo_laser_core::MAX_CONNECTION_CHARS;
            if address.chars().count() > limit {
                return Err(format!("The address is at most {limit} characters."));
            }
            address.clone_into(&mut v.connection.connector_address);
        }
        "safe_height_mm" => {
            let max = v.z_travel.as_mm();
            if !(0.5..=max).contains(&n) {
                return Err(format!("Safe height is 0.5 to {max} mm."));
            }
            v.safe_height = Length::from_mm(n);
            v.change = v.change.clamped(v.safe_height, v.z_travel);
        }
        _ => return Err(String::new()),
    }
    Ok(v)
}

/// The tool change values of `v` with the change or probe field `key` set from `text` (its
/// number `n`) (`specs/0161` criteria 75, 76, `ux-notes.md` 21.4); `None` for another key.
fn edit_cnc_change(
    v: &curvyo_cnc_core::CncValues,
    key: &str,
    text: &str,
    n: f64,
) -> Result<Option<curvyo_cnc_core::ToolChange>, String> {
    let mut c = v.change;
    let z = v.z_travel.as_mm();
    match key {
        "change_height_mm" => {
            let safe = v.safe_height.as_mm();
            if !(safe..=z).contains(&n) {
                return Err(format!("Change height is {safe:.1} to {z:.1} mm."));
            }
            c.change_height = Length::from_mm(n);
        }
        "spin_up_s" => {
            c.spin_up = curvyo_cnc_core::SpinUpS::new(n).ok_or("Spin-up is 0 to 30 s.")?;
        }
        "probe" => {
            c.probe = match text {
                "on" => true,
                "off" => false,
                _ => return Err(String::new()),
            };
        }
        "probe_plate_mm" => {
            c.plate = curvyo_cnc_core::PlateMm::new(n).ok_or("Plate thickness is 0 to 50 mm.")?;
        }
        "probe_feed_mm_min" => {
            c.probe_feed =
                curvyo_cnc_core::ProbeFeedMmMin::new(n).ok_or("Probe feed is 10 to 500 mm/min.")?;
        }
        "probe_distance_mm" => {
            if !(1.0..=z).contains(&n) {
                return Err(format!("Probe distance is 1 to {} mm.", super::number(z)));
            }
            c.probe_distance = Length::from_mm(n);
        }
        _ => return Ok(None),
    }
    Ok(Some(c))
}
