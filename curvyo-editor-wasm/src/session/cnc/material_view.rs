//! What the Tools tab's Materials group and an operation row show of a CNC material
//! (`specs/hhhm-cnc-materials` criteria 3 to 5, 12 to 16, 18, `ux-notes.md` 1 to 3, 7, 8): the
//! rows with their ranges and result line, the page's pick, and the Source, result and Reason
//! lines of each number of an operation.

use curvyo_cnc_core::{
    Calculated, CncMaterial, DEFAULT_MATERIAL, FeedMmMin, MachineLimits, NumberSource, OpKind,
    OperationSettings, Reason, STARTER_SOURCE, Tool, ToolNumbers, calculate, fz_nm_text, fz_text,
    number, reason_text, vc_text,
};
use serde_json::{Value, json};

use super::super::Session;
use super::CncPage;
use super::material_library::CncMaterialLibrary;
use super::view_json::grouped;

/// The tool the result lines name (criterion 5, UX D2): the tool of the page's first CNC
/// operation, else the first tool of the page's list.
fn first_tool(page: &CncPage) -> &Tool {
    page.operations
        .iter()
        .find(|op| CncPage::kind_of(op).is_some())
        .map_or(&page.tools[0], |op| page.tool(&page.settings_of(op).0.tool))
}

/// "= 24,000 rpm, 2,943 mm/min for Flat 3.175 mm": what `material` gives the page's first tool
/// at the page's safe range (criterion 5); `None` without a spindle range.
fn result_line(page: &CncPage, material: &CncMaterial) -> Option<String> {
    let tool = first_tool(page);
    let limits = MachineLimits::of(&page.copy.values, false);
    let calc = calculate(material, tool, &limits, page.safe_range)?;
    Some(format!(
        "= {} rpm, {} mm/min for {}",
        grouped(calc.rpm.get()),
        grouped(whole(calc.feed)),
        tool.name()
    ))
}

/// A feed or plunge as whole mm/min.
pub(super) fn whole(feed: FeedMmMin) -> u32 {
    // invariant: a feed lies within 1 to 50 000
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = feed.get().round() as u32;
    n
}

/// "250–500 m/min · 0.050–0.600 mm": the second line of a material row (UX 2).
fn ranges_line(m: &CncMaterial) -> String {
    format!(
        "{}–{} m/min · {}–{} mm",
        m.cutting.min().get(),
        m.cutting.max().get(),
        fz_nm_text(m.fz.min().nm()),
        fz_nm_text(m.fz.max().nm())
    )
}

/// The Materials group's row of `material`.
fn material_row(page: &CncPage, material: &CncMaterial, section: &str) -> Value {
    let line2 = if section == "project" {
        "Not in your library".to_owned()
    } else {
        ranges_line(material)
    };
    json!({
        "id": material.id,
        "name": material.name,
        "section": section,
        "line2": line2,
        "cutting": [material.cutting.min().get(), material.cutting.max().get()],
        "fz": [fz_nm_text(material.fz.min().nm()), fz_nm_text(material.fz.max().nm())],
        "note": material.note,
        "source": (section == "starter").then_some(STARTER_SOURCE),
        "result": result_line(page, material),
    })
}

impl Session {
    /// The Materials group's rows (criteria 3, 4, 5): the starters in their fixed order, the
    /// own materials by name, the page's copy neither holds ("In this project"), then the damaged
    /// and newer records.
    pub(in crate::session) fn cnc_material_rows(&self, page: &CncPage) -> Vec<Value> {
        let library = &self.manufacturing.cnc.materials;
        let mut rows: Vec<Value> = CncMaterialLibrary::starters()
            .iter()
            .map(|m| material_row(page, m, "starter"))
            .collect();
        rows.extend(
            library
                .sorted()
                .into_iter()
                .map(|m| material_row(page, m, "own")),
        );
        if let Some(copy) = page
            .material_copy
            .as_ref()
            .filter(|c| page.material.is_some() && library.find_or_starter(&c.id).is_none())
        {
            rows.push(material_row(page, copy, "project"));
        }
        rows.extend(library.skipped.iter().map(|s| {
            let newer = s.reason == "Needs a newer Curvyo";
            json!({
                "id": s.id,
                "name": if newer { "Newer version" } else { "Damaged material" },
                "section": if newer { "newer" } else { "damaged" },
                "line2": if newer { "Newer version" } else { s.reason.as_str() },
                "cutting": [],
                "fz": [],
                "note": "",
                "source": null,
                "result": null,
            })
        }));
        rows
    }

    /// The CNC materials of the active page's Material pick (criteria 4, 9, UX 7), `None` off
    /// one: the key of the picked entry and the entries (own CNC materials by name, each with its
    /// id, then the tool-row names no material carries), beside the pick's `value` and `names`.
    pub(in crate::session) fn cnc_material_options(&self) -> Option<Value> {
        let page = self.active_cnc()?;
        let library = &self.manufacturing.cnc.materials;
        let mut options: Vec<(String, String, String)> = library
            .sorted()
            .into_iter()
            .map(|m| (m.name.clone(), m.id.clone(), m.id.clone()))
            .collect();
        // A starter whose name a maker's own material carries is not offered (UX: the own one
        // beats it).
        let starters: Vec<CncMaterial> = CncMaterialLibrary::starters()
            .into_iter()
            .filter(|s| {
                !options
                    .iter()
                    .any(|(n, _, _)| n.eq_ignore_ascii_case(&s.name))
            })
            .collect();
        if let Some(copy) = page
            .material_copy
            .as_ref()
            .filter(|c| page.material.is_some() && library.find_or_starter(&c.id).is_none())
        {
            options.push((copy.name.clone(), copy.id.clone(), copy.id.clone()));
        }
        let tool_names = curvyo_cnc_core::material_names(
            self.manufacturing
                .cnc
                .tools
                .own
                .iter()
                .map(|t| &t.tool)
                .chain(&page.copies),
        );
        for name in tool_names {
            if !options
                .iter()
                .any(|(n, _, _)| n.eq_ignore_ascii_case(&name))
                && !starters.iter().any(|s| s.name.eq_ignore_ascii_case(&name))
            {
                options.push((name.clone(), String::new(), format!("name:{name}")));
            }
        }
        options.sort_by_key(|(name, id, _)| (name.to_lowercase(), id.clone()));
        // The starters stand first, in their fixed order.
        let mut listed: Vec<(String, String, String)> = starters
            .into_iter()
            .map(|s| (s.name, s.id.clone(), s.id))
            .collect();
        listed.extend(options);
        let key = page.cnc_material.as_ref().map_or_else(
            || {
                page.material
                    .as_deref()
                    .map_or_else(|| DEFAULT_MATERIAL.to_owned(), |n| format!("name:{n}"))
            },
            |m| m.id.clone(),
        );
        Some(json!({
            "valueKey": key,
            "options": listed
                .iter()
                .map(|(name, id, key)| json!({"name": name, "materialId": id, "key": key}))
                .collect::<Vec<_>>(),
            "missing": page.cnc_material.as_ref()
                .filter(|_| !page.material_in_library)
                .map(|m| json!({"id": m.id, "name": m.name})),
        }))
    }
}

impl Session {
    /// The page's Safe range slider and its two result lines (criterion 12, UX 7.2), `None` while
    /// the page's Material is no CNC material: "Flat 3.175 mm: 313 m/min, 0.061 mm per tooth" for
    /// the page's first tool and "Window 0.050 to 0.095 mm".
    pub(in crate::session) fn cnc_safe_range_view(&self) -> Option<Value> {
        let page = self.active_cnc()?;
        let material = page.cnc_material.as_deref()?;
        let tool = first_tool(&page);
        let limits = MachineLimits::of(&page.copy.values, false);
        let calc = calculate(material, tool, &limits, page.safe_range);
        let line = calc.as_ref().map_or_else(
            || tool.name(),
            |c| {
                format!(
                    "{}: {} m/min, {} mm per tooth",
                    tool.name(),
                    vc_text(c.vc_centi),
                    fz_text(c.fz_centi_nm)
                )
            },
        );
        Some(json!({
            "value": page.safe_range.get(),
            "line": line,
            "window": calc.map(|c| format!(
                "Window {} to {} mm",
                fz_nm_text(c.window.low_nm),
                fz_nm_text(c.window.high_nm)
            )),
        }))
    }
}

/// The typed number's line: "Typed · Material 2,943" (the number the source behind it gives).
fn typed_line(source: NumberSource, behind: u32) -> String {
    format!("Typed · {} {}", source.word(), grouped(behind))
}

/// The Reason lines of a calculated number, by what they explain.
fn reasons_of(calc: Option<&Calculated>, pick: impl Fn(&Reason) -> bool) -> Vec<String> {
    calc.map(|c| {
        c.reasons
            .iter()
            .filter(|r| pick(r))
            .map(reason_text)
            .collect()
    })
    .unwrap_or_default()
}

/// "Cuts at 239 m/min, 0.061 mm per tooth" and "Window 0.050 to 0.095 mm for 3.175 mm": what the
/// calculated number really cuts at and the window it used (criteria 11, 17); null without one.
fn result_entries(calc: Option<&Calculated>, tool: &Tool) -> [(&'static str, Value); 2] {
    let cuts = calc.map_or(Value::Null, |c| {
        Value::from(format!(
            "Cuts at {} m/min, {} mm per tooth",
            vc_text(c.actual_vc_centi),
            fz_text(c.actual_fz_centi_nm)
        ))
    });
    let window = calc.map_or(Value::Null, |c| {
        Value::from(format!(
            "Window {} to {} mm for {} mm",
            fz_nm_text(c.window.low_nm),
            fz_nm_text(c.window.high_nm),
            number(tool.diameter.get())
        ))
    });
    [("cuts", cuts), ("window", window)]
}

/// The operation's Safe range keys: shown while the page's Material is a CNC material, its
/// effective position, whether it is the operation's own, and the line under it.
fn safe_range_entries(
    page: &CncPage,
    s: &OperationSettings,
    base: &ToolNumbers,
    both_typed: bool,
) -> [(&'static str, Value); 4] {
    let own = s.safe_range.is_some();
    let line = if base.source == NumberSource::Tool {
        format!(
            "Not used: the tool's own {} row",
            page.cnc_material.as_ref().map_or("", |m| m.name.as_str())
        )
    } else if both_typed {
        "Not used: typed numbers".to_owned()
    } else if own {
        format!("Typed · Page {} %", page.safe_range.get())
    } else {
        "Page".to_owned()
    };
    [
        ("safeRangeShown", Value::from(page.cnc_material.is_some())),
        (
            "safeRange",
            Value::from(s.safe_range.unwrap_or(page.safe_range).get()),
        ),
        ("safeRangeOwn", Value::from(own)),
        ("safeRangeLine", Value::from(line)),
    ]
}

/// The numbers of an operation row with where each comes from (criteria 11 to 16, 18, UX 8): the
/// spindle speed and the step-down it runs with, the Source line of each of Feed, Plunge,
/// Spindle speed and Step-down, the Reason lines, the cutting speed and feed per tooth it really
/// cuts at with the window, the Safe range of the operation and the label of Reset while a number
/// is typed. A typed number is never second-guessed: no result and no Reason line for it.
pub(in crate::session) fn operation_sources(
    page: &CncPage,
    s: &OperationSettings,
) -> serde_json::Map<String, Value> {
    // What the source behind a typed spindle speed gives, and what the operation runs with.
    let base = page.operation_base(s);
    let tool = &page.operation_numbers(s).tool;
    let calc = base.calc.as_ref();
    let rpm_typed = s.rpm.is_some();
    let both_typed = rpm_typed && s.feed.is_some();
    let mut out = serde_json::Map::new();
    let mut put = |key: &str, value: Value| {
        out.insert(key.to_owned(), value);
    };
    put("rpm", Value::from(tool.rpm.get()));
    put("rpmTyped", Value::from(rpm_typed));
    put(
        "spindleMax",
        Value::from(page.copy.values.spindle_max.get()),
    );
    put("stepDown_mm", Value::from(tool.step_down.get()));
    let word = base.source.word().to_owned();
    put(
        "rpmLine",
        Value::from(if rpm_typed {
            typed_line(base.source, base.tool.rpm.get())
        } else {
            word.clone()
        }),
    );
    let carve = matches!(s.kind, OpKind::VCarve | OpKind::Chamfer);
    put(
        "stepDownLine",
        Value::from(match (base.source, carve) {
            (NumberSource::Material, true) => "Max depth · one pass".to_owned(),
            (NumberSource::Material, false) => "Default · 50 % of diameter".to_owned(),
            _ => word.clone(),
        }),
    );
    put(
        "feedLine",
        Value::from(s.feed.map_or_else(
            || word.clone(),
            |_| typed_line(base.source, whole(base.tool.feed)),
        )),
    );
    put(
        "plungeLine",
        Value::from(s.plunge.map_or_else(
            || word.clone(),
            |_| typed_line(base.source, whole(base.tool.plunge)),
        )),
    );
    let shown = |on: bool, pick: fn(&Reason) -> bool| {
        if on {
            reasons_of(calc, pick)
        } else {
            Vec::new()
        }
    };
    put(
        "rpmReasons",
        json!(shown(!rpm_typed, |r| matches!(
            r,
            Reason::SpindleLimited { .. }
        ))),
    );
    put(
        "feedReasons",
        json!(shown(!rpm_typed && s.feed.is_none(), |r| matches!(
            r,
            Reason::FeedLimited { .. } | Reason::Rubbing { .. }
        ))),
    );
    put(
        "plungeReasons",
        json!(shown(s.plunge.is_none(), |r| matches!(
            r,
            Reason::PlungeLimited { .. }
        ))),
    );
    for (key, value) in result_entries(calc.filter(|_| !both_typed), tool) {
        put(key, value);
    }
    for (key, value) in safe_range_entries(page, s, &base, both_typed) {
        put(key, value);
    }
    let reset = if base.source == NumberSource::Material {
        "Reset to material"
    } else {
        "Reset to tool"
    };
    put("resetLabel", Value::from(reset));
    out
}
