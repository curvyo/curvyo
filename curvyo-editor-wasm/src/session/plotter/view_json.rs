//! The active plotter page as JSON for the front end (`specs/0159-cutting-plotter` criteria 1 to
//! 10, 31 to 36, 69, `ux-notes.md` 4, 6, 7, 9, 19.4, 22): machine, operations, checks, total and
//! Export.

use curvyo_cutter_core::{
    BUILTINS, Blade, Carriage, CutterSettings, CutterValues, FoilSize, OpKind, OutputFormat,
    PathOptions, PlayAxis, ScoreTool, Tool, kind_offered, missing_text, offered,
};
use serde_json::{Value, json};

use super::super::Session;
use super::PlotterPage;
use super::job::PlotterJob;

/// "1 item", "3 items".
fn items(n: usize) -> String {
    if n == 1 {
        "1 item".to_owned()
    } else {
        format!("{n} items")
    }
}

/// "About 3 min 40 s", "About 12 s".
fn about(seconds: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a job time is finite and positive, far below u64::MAX seconds
    let s = seconds.max(0.0).ceil() as u64;
    match (s / 60, s % 60) {
        (0, s) => format!("About {s} s"),
        (m, 0) => format!("About {m} min"),
        (m, s) => format!("About {m} min {s} s"),
    }
}

/// `mm` in metres with two decimals.
fn metres(mm: f64) -> String {
    format!("{:.2} m", mm / 1000.0)
}

/// Below this a cut or draw length is no part of the total line, mm.
const NO_LENGTH_MM: f64 = 1e-6;

/// The total's lengths line (`ux-notes.md` 9): "Cut 1.24 m · draw 0.56 m · travel 0.88 m", a cut
/// or draw part left out while it is zero (UX review 2026-12 P3 28), the first word capitalised,
/// the tool changes when above 0.
fn lengths_line(cut: f64, draw: f64, travel: f64, changes: usize) -> String {
    let mut parts: Vec<String> = [("cut", cut), ("draw", draw)]
        .into_iter()
        .filter(|(_, mm)| *mm > NO_LENGTH_MM)
        .map(|(word, mm)| format!("{word} {}", metres(mm)))
        .collect();
    parts.push(format!("travel {}", metres(travel)));
    match changes {
        0 => {}
        1 => parts.push("1 tool change".to_owned()),
        n => parts.push(format!("{n} tool changes")),
    }
    let line = parts.join(" · ");
    let mut chars = line.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The play bar's axis of `page` (UX C14): time on HPGL, path length on Design Space.
pub(in crate::session) fn axis(page: &PlotterPage) -> PlayAxis {
    if page.copy.values.output_format.sets_numbers() {
        PlayAxis::Millimetres
    } else {
        PlayAxis::Seconds
    }
}

/// The play readout at `value` of `axis` (UX unify 7): "1 min 2 s of 3 min 40 s", "0.62 of
/// 1.80 m"; the whole job for `None`.
fn play_readout(built: &PlotterJob, axis: PlayAxis, value: Option<f64>) -> Value {
    let total = built.job.axis_total(axis);
    let at = value.unwrap_or(total).clamp(0.0, total);
    let text = match axis {
        PlayAxis::Seconds => {
            let d = super::super::cnc::duration;
            format!("{} of {}", d(at), d(total))
        }
        PlayAxis::Millimetres => format!("{:.2} of {}", at / 1000.0, metres(total)),
    };
    json!({ "position": at, "length": total, "text": text })
}

impl Session {
    /// Moves the plotter page's play head to `value` of its axis (session state, no step).
    pub(in crate::session) fn set_plotter_play(&mut self, value: f64) {
        let Some(page) = self.active_plotter() else {
            return;
        };
        let total = self
            .plotter_job(&page, super::job::JobBuild::Cached)
            .job
            .axis_total(axis(&page));
        self.manufacturing.plotter.play = Some(value.clamp(0.0, total));
    }
}

impl Session {
    /// The active plotter page's view; `null` on another page.
    #[must_use]
    pub fn plotter_view_json(&self) -> String {
        self.plotter_view()
            .map_or_else(|| "null".to_owned(), |v| v.to_string())
    }

    /// The machine list of Add page with Plotter (criterion 2): every plotter profile with its
    /// page size, the Cricut Maker 3 chosen, as `[{"id", "name", "width", "height", "chosen"}]`.
    #[must_use]
    pub fn plotter_profiles_json(&self) -> String {
        let profiles = self.plotter_profiles();
        let chosen = self.preselected_machine(
            curvyo_cutter_core::PROCESS_ID,
            profiles.iter().map(|p| p.id.as_str()),
            curvyo_cutter_core::DEFAULT_BUILTIN.id,
        );
        let rows: Vec<Value> = profiles
            .iter()
            .map(|p| {
                let size = p.values.page_size();
                json!({
                    "id": p.id,
                    "name": p.values.name,
                    "width": (size.width.as_mm() * 10.0).round() / 10.0,
                    "height": (size.height.as_mm() * 10.0).round() / 10.0,
                    "chosen": p.id == chosen,
                })
            })
            .collect();
        Value::Array(rows).to_string()
    }

    /// The machine profiles of the Machine list: id, name and whether it is a built-in.
    fn plotter_profile_choices(&self) -> Vec<Value> {
        self.plotter_profiles()
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "name": p.values.name,
                    "builtin": BUILTINS.iter().any(|b| b.id == p.id),
                })
            })
            .collect()
    }

    /// Send on an own HPGL, GPGL or `CutcutGo` machine with an address, greyed with the connector's
    /// kind when it drives another machine (criteria 92, 95, 96); `ready` when the job can go.
    fn send_json(&self, ready: bool) -> Option<Value> {
        self.plotter_connector().map(|(id, address, shape)| {
            let cause = self.send_shape_cause(shape);
            json!({"profileId": id, "address": address, "enabled": ready && cause.is_none(), "cause": cause})
        })
    }

    /// The view as a value, `None` on another page.
    pub(in crate::session) fn plotter_view(&self) -> Option<Value> {
        let page = self.active_plotter()?;
        let built = self.plotter_job(&page, super::job::JobBuild::Cached);
        let values = &page.copy.values;
        let format = values.output_format;
        let hidden_numbers = format.sets_numbers();
        let area = page.cut_area();
        let profiles = self.plotter_profile_choices();
        let operations = self.plotter_rows(&page, &built, hidden_numbers);
        let changes = tool_changes(&page, &built);
        let lengths = built.job.lengths_mm();
        let running: usize = built.counts.iter().sum();
        let runs = page
            .operations
            .iter()
            .filter(|op| op.output && PlotterPage::kind_of(op).is_some())
            .count();
        let checks = checks(&page, &built);
        let blocked = checks.iter().any(|c| c["severity"] == "block");
        let total = total_json(&built, runs, running, (hidden_numbers, changes), lengths);
        Some(json!({
            "id": page.id.full_id(),
            "page": page.page.id,
            "profile": {
                "id": page.copy.id,
                "name": values.name,
                "outputFormat": format.key(),
                "output": format.label(),
                "setsNumbers": hidden_numbers,
                "maxSpeed": values.max_speed.get(),
                "defaultPressure": values.default_pressure.get(),
                "defaultSpeed": values.default_speed.get(),
                "area": format!("{:.1} × {:.1} mm", area.w, area.h),
            },
            "profiles": profiles,
            "operations": operations,
            // Criterion 46: a kind whose tool the machine lacks is absent.
            "kinds": kinds_json(&page),
            "checks": checks,
            "total": total,
            "play": play_readout(&built, axis(&page), self.manufacturing.plotter.play),
            "toolLine": super::play::tool_line(&page, &built, self.manufacturing.plotter.play),
            "machineLine": format!("{} · {}", values.name, format.label()),
            "exportAllowed": !blocked && !built.job.is_empty(),
            "fileType": super::export::file_type(values),
            "toolpath": self.toolpath_view_pressed(page.id),
            // Criteria 92, 95, 96: Send on an own HPGL, GPGL or CutcutGo machine with an address,
            // greyed with the connector's kind when it drives another machine.
            "send": self.send_json(!blocked && !built.job.is_empty()),
            // Criterion 17: damaged values read as their defaults, with a notice.
            "notice": (page.copy_damaged + built.damaged > 0)
                .then_some("Some stored values could not be read and show their defaults."),
        }))
    }
}

/// The Total block: the time, how many operations run and the lengths line.
fn total_json(
    built: &PlotterJob,
    runs: usize,
    running: usize,
    (hidden_numbers, changes): (bool, usize),
    lengths: curvyo_cutter_core::Lengths,
) -> Value {
    json!({
        "time": (!hidden_numbers && !built.job.is_empty()).then(|| about(built.job.seconds())),
        "runs": format!("Runs {} {}, {}.", runs, if runs == 1 { "operation" } else { "operations" }, items(running)),
        "lengths": lengths_line(lengths.cut, lengths.draw, lengths.travel, changes),
    })
}

/// The kinds the Add menu offers, each with what it would do (criterion 46: a kind whose tool the
/// machine lacks is absent).
fn kinds_json(page: &PlotterPage) -> Vec<Value> {
    OpKind::ALL
        .iter()
        .filter(|&&kind| kind_offered(kind, &page.copy.values))
        .map(|&kind| {
            let last = page
                .operations
                .iter()
                .rev()
                .find(|op| PlotterPage::kind_of(op) == Some(kind));
            json!({
                "kind": kind.key(),
                "label": kind.label(),
                "description": last.map_or_else(
                    || format!("Creates {}", page.next_name(kind)),
                    |op| format!("Assigns to {}", op.name),
                ),
            })
        })
        .collect()
}

/// How many tool changes the job of `page` has (criteria 51, 69): Design Space and two-carriage
/// GPGL pages only.
fn tool_changes(page: &PlotterPage, built: &PlotterJob) -> usize {
    super::play::tool_plan(page, built).map_or(0, |plan| plan.changes.len())
}

impl Session {
    /// The Operations rows of `page` (criteria 8, 36, 50, 59 to 61): each with its numbers, line
    /// 3, the material pick and whether it unfolds; a test cut with its cells and pressures.
    fn plotter_rows(&self, page: &PlotterPage, built: &PlotterJob, hidden: bool) -> Vec<Value> {
        // UX 21.2: with a material of the machine every row unfolds for the pick (Proposal: a
        // machine without materials keeps the rows of slices 1 to 4).
        // A DXF page has no materials (criterion 77, C37).
        let format = page.copy.values.output_format;
        let picks =
            format.has_materials() && !self.cutter_materials_of(page.copy.id.as_deref()).is_empty();
        page.operations
            .iter()
            .enumerate()
            .map(|(index, op)| {
                let count = built.counts.get(index).copied().unwrap_or(0);
                if super::test_cut::is_test_cut(op) {
                    return test_cut_row(page, op, index);
                }
                let kind = PlotterPage::kind_of(op);
                let (numbers, line3, unfolds) = match kind {
                    Some(kind) => {
                        let (s, _) = self.plotter_run_settings(page, kind, op);
                        let (o, _) = PlotterPage::options_of(kind, op);
                        let mut numbers = json!({
                            // `CutcutGo` writes no Pressure (criterion 85, C39): kept, not shown.
                            "pressure": (hidden || format.writes_pressure()).then_some(s.pressure.get()),
                            "speed": s.speed.get(),
                            "passes": s.passes.get(),
                            "tool": o.tool.key(),
                            "setsNumbers": hidden,
                            "material": if format.has_materials() { self.row_material(page, kind, op) } else { Value::Null },
                        });
                        if let Some(map) = numbers.as_object_mut() {
                            for (key, value) in o.write(kind) {
                                map.insert(key, value);
                            }
                        }
                        let strip = format.is_design_space().then(|| strip(kind, &o, &page.copy.values)).flatten();
                        let linked = numbers["material"]["currentId"].is_string();
                        let (line, unfolds) = if page.missing_tool(op).is_some() {
                            // Criterion 50: muted line 3; the row unfolds only for its strip.
                            ("Not on this machine".to_owned(), strip.is_some())
                        } else {
                            let shown = super::weeding_row::written(kind, s, &o);
                            let (line, unfolds) = line3(kind, shown, &o, format, strip.is_some());
                            let word = (line != format.set_text()).then_some(line.as_str());
                            let line = self
                                .material_line3(page, kind, op, word)
                                .unwrap_or_else(|| line.clone());
                            let line = super::weeding_row::line3_with(line, kind, &o, format);
                            (line, unfolds || picks || linked || kind.has_weeding())
                        };
                        if let (Some(map), Some(strip)) = (numbers.as_object_mut(), strip) {
                            map.insert("strip".to_owned(), strip);
                        }
                        if let Some(map) = numbers.as_object_mut() {
                            super::weeding_row::add_parts(map, kind, &o, format);
                        }
                        let (line, unfolds) = gpgl_part(&mut numbers, kind, super::weeding_row::written(kind, s, &o), &o, &page.copy.values)
                            .map_or((line.clone(), unfolds), |prefix| (format!("{prefix}{line}"), true));
                        (numbers, line, unfolds)
                    }
                    None => (Value::Null, "Unknown kind".to_owned(), false),
                };
                json!({
                    "id": op.id,
                    "name": op.name,
                    "kind": kind.map(OpKind::key),
                    "number": index + 1,
                    "line2": format!("{} · {}", kind.map_or("Unknown", OpKind::label), items(count)),
                    "line3": line3,
                    "numbers": numbers,
                    "output": op.output,
                    "missing": page.missing_tool(op).is_some(),
                    "unfolds": unfolds,
                })
            })
            .collect()
    }
}

/// A GPGL row's parts (`ux-notes.md` 22.2, C35): the "Force 13 · speed 4" line of what the file
/// writes and, on a two-carriage page, the Carriage strip; returns line 3's prefix "Tool 2 · " on
/// a two-carriage page, `None` elsewhere.
fn gpgl_part(
    numbers: &mut Value,
    kind: OpKind,
    s: CutterSettings,
    o: &PathOptions,
    values: &CutterValues,
) -> Option<String> {
    if values.output_format != OutputFormat::Gpgl {
        return None;
    }
    let map = numbers.as_object_mut()?;
    map.insert(
        "writes".to_owned(),
        Value::from(format!(
            "Force {} · speed {}",
            values.force.force_of(s.pressure),
            values.gpgl.speed_level(s.speed, values.max_speed)
        )),
    );
    if !values.two_carriages() {
        return None;
    }
    let carriage = o.carriage_of(kind, values.cut_carriage);
    map.insert(
        "carriage".to_owned(),
        json!({
            "field": curvyo_cutter_core::KEY_CARRIAGE,
            "label": "Carriage",
            "value": carriage.key(),
            "cells": Carriage::ALL.iter().map(|c| json!({"id": c.key(), "label": c.label()})).collect::<Vec<_>>(),
        }),
    );
    Some(format!("{} · ", carriage.label()))
}

/// A test cut's row (UX 21.3): "Test cut · 5 cells", "20 to 60 %, 20 mm/s, 1 ×"; its fields
/// edit in the Test cut bar.
fn test_cut_row(
    page: &PlotterPage,
    op: &curvyo_document_core::OperationSnapshot,
    index: usize,
) -> Value {
    let (f, _) = page.test_cut_fields(op);
    let cells = if f.cells == 1 { "cell" } else { "cells" };
    json!({
        "id": op.id,
        "name": op.name,
        "kind": curvyo_cutter_core::TEST_CUT_KIND,
        "number": index + 1,
        "line2": format!("Test cut · {} {cells}", f.cells),
        "line3": format!(
            "{} to {} %, {} mm/s, {} ×",
            f.pressure_from.get(),
            f.pressure_to.get(),
            f.speed.get(),
            f.passes.get()
        ),
        "numbers": Value::Null,
        "testCut": { "testId": f.test_id, "pressures": f.pressures().iter().map(|p| p.get()).collect::<Vec<_>>() },
        "output": op.output,
        "missing": false,
        "unfolds": false,
    })
}

/// A Design Space row's Choice strip (`ux-notes.md` 19.4, 20.4, C23): Score's Tool, Cut's Blade
/// and Foil's Size, each cell only while the machine has its tool on or it is the stored value;
/// `None` for another kind or a strip of one cell.
fn strip(kind: OpKind, o: &PathOptions, values: &CutterValues) -> Option<Value> {
    let has = |tool: Tool| offered(values).contains(&tool);
    let (field, label, cells, break_after): (&str, &str, Vec<(&str, &str)>, &[&str]) = match kind {
        OpKind::Score => (
            "tool",
            "Tool",
            [ScoreTool::Stylus, ScoreTool::Wheel]
                .into_iter()
                .filter(|t| *t == o.tool || *t == ScoreTool::Stylus || has(Tool::ScoringWheel))
                .map(|t| (t.key(), t.label()))
                .collect(),
            &[],
        ),
        OpKind::Cut => (
            "blade",
            "Blade",
            Blade::ALL
                .into_iter()
                .filter(|b| match b {
                    Blade::FinePoint | Blade::DeepPoint => true,
                    Blade::Rotary => *b == o.blade || has(Tool::RotaryBlade),
                    Blade::Knife => *b == o.blade || has(Tool::KnifeBlade),
                })
                .map(|b| (b.key(), b.label()))
                .collect(),
            &["deep_point"],
        ),
        OpKind::Foil => (
            "size",
            "Size",
            FoilSize::ALL
                .into_iter()
                .map(|z| (z.key(), z.label()))
                .collect(),
            &[],
        ),
        _ => return None,
    };
    (cells.len() > 1).then(|| {
        json!({
            "field": field,
            "label": label,
            "value": match kind {
                OpKind::Score => o.tool.key(),
                OpKind::Cut => o.blade.key(),
                _ => o.size.key(),
            },
            "cells": cells.iter().map(|(id, label)| json!({"id": id, "label": label})).collect::<Vec<_>>(),
            "breakAfter": break_after,
        })
    })
}

/// A row's line 3 and whether it unfolds (`ux-notes.md` 19.4, 20.4, 23, 24.2, C22, C38, C39): on
/// HPGL the numbers, with Perforate's lengths first, without Pressure on `CutcutGo`; where the
/// machine sets them only what the file carries, and a row unfolds only when it holds something
/// Curvyo writes (its lengths or a `strip`).
fn line3(
    kind: OpKind,
    s: CutterSettings,
    o: &PathOptions,
    format: OutputFormat,
    strip: bool,
) -> (String, bool) {
    let mm = |n: curvyo_cutter_core::Hundredths| super::super::machines::number(n.mm());
    let lengths = format!("{} mm cut, {} mm gap", mm(o.dash.cut), mm(o.dash.gap));
    let numbers = if format.writes_pressure() {
        format!("{} %, {} mm/s", s.pressure.get(), s.speed.get())
    } else {
        format!("{} mm/s", s.speed.get())
    };
    if format.sets_numbers() {
        let ds = format.is_design_space();
        let line = match kind {
            OpKind::Perforate => return (lengths, true),
            OpKind::Score if ds => o.tool.label().to_owned(),
            OpKind::Cut if ds && o.blade != Blade::FinePoint => o.blade.tool_name().to_owned(),
            OpKind::Foil if ds => format!("Foil {}", o.size.label().to_lowercase()),
            _ => format.set_text().to_owned(),
        };
        return (line, strip);
    }
    let line = match kind {
        OpKind::Perforate => format!("{lengths} · {numbers}"),
        OpKind::Draw => numbers,
        _ => format!("{numbers}, {} ×", s.passes.get()),
    };
    (line, true)
}

fn checks(page: &PlotterPage, built: &PlotterJob) -> Vec<Value> {
    let mut out = Vec::new();
    if !built.outside.is_empty() {
        let n = built.outside.len();
        let verb = if n == 1 { "lies" } else { "lie" };
        let area = page.cut_area();
        let text = format!(
            "{} {verb} outside the {} × {} mm work area.",
            items(n),
            super::super::machines::number(area.w),
            super::super::machines::number(area.h)
        );
        out.push(json!({
            "severity": "block",
            "text": text,
            "items": built.outside,
        }));
    }
    if built.job.is_empty() {
        out.push(json!({"severity": "block", "text": "Nothing runs. Assign items to an operation.", "items": []}));
    }
    // Criterion 50: one warn line per operation whose tool the machine lacks; Export goes on.
    for &(list, tool) in &built.missing {
        out.push(json!({
            "severity": "warn",
            "text": missing_text(&page.operations[list].name, tool),
            "items": [],
        }));
    }
    if page.copy.id.as_deref() == Some(curvyo_cutter_core::GENERIC_HPGL_CUTTER.id)
        && page.copy.values.output_format == OutputFormat::Hpgl
    {
        out.push(json!({
            "severity": "warn",
            "text": "The machine is Generic HPGL cutter; its limits may not match yours.",
            "items": [],
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_lengths_read_as_the_ux_notes_write_them() {
        assert_eq!(about(220.0), "About 3 min 40 s");
        assert_eq!(about(11.2), "About 12 s");
        assert_eq!(about(120.0), "About 2 min");
        assert_eq!(metres(1240.0), "1.24 m");
    }

    #[test]
    fn the_lengths_line_leaves_out_a_zero_cut_or_draw() {
        assert_eq!(
            lengths_line(1240.0, 560.0, 880.0, 2),
            "Cut 1.24 m · draw 0.56 m · travel 0.88 m · 2 tool changes"
        );
        assert_eq!(
            lengths_line(1240.0, 0.0, 880.0, 0),
            "Cut 1.24 m · travel 0.88 m"
        );
        assert_eq!(
            lengths_line(0.0, 560.0, 880.0, 1),
            "Draw 0.56 m · travel 0.88 m · 1 tool change"
        );
        assert_eq!(lengths_line(0.0, 0.0, 0.0, 0), "Travel 0.00 m");
    }
}
