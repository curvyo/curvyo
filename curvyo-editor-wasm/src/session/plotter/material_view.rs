//! What the plotter Materials tab shows (`specs/0159-cutting-plotter` criteria 56, 57,
//! `ux-notes.md` 21.1): the page machine's cutter materials with their bodies' values.

use curvyo_cutter_core::{CutterMaterial, MaterialTool};
use serde_json::{Value, json};

use super::super::Session;

impl Session {
    /// The plotter Materials tab (criteria 56, 57, UX 21.1): the page machine's materials in
    /// order, then each damaged or newer record once, as `{ hpgl, maxSpeed, nextName, rows }`;
    /// `{ "rows": [] }` off a plotter page.
    #[must_use]
    pub fn cutter_materials_view_json(&self) -> String {
        let Some(page) = self.active_plotter() else {
            return json!({ "rows": [] }).to_string();
        };
        let hpgl = !page.copy.values.output_format.sets_numbers();
        // `CutcutGo` has no test cut (criterion 85, C41): its line 2 counts the sets only.
        let tests = page.copy.values.output_format.writes_pressure();
        let mut rows: Vec<Value> = self
            .page_cutter_materials()
            .into_iter()
            .map(|m| material_row(m, hpgl, tests))
            .collect();
        let count = rows.len();
        rows.extend(
            self.manufacturing
                .plotter
                .materials
                .skipped
                .iter()
                .map(|s| {
                    json!({
                        "id": s.id,
                        "name": if s.reason == "Needs a newer Curvyo" { "Needs a newer Curvyo" } else { "Damaged material" },
                        "damaged": true,
                        "line2": s.reason,
                    })
                }),
        );
        json!({
            "hpgl": hpgl,
            "pressure": tests,
            "maxSpeed": page.copy.values.max_speed.get(),
            "nextName": format!("Material {}", count + 1),
            "rows": rows,
        })
        .to_string()
    }
}

/// One row of the tab with its unfolded body's values (UX 21.1).
fn material_row(m: &CutterMaterial, hpgl: bool, tests_shown: bool) -> Value {
    let sets = |n: usize| if n == 1 { "set" } else { "sets" };
    let tests = |n: usize| if n == 1 { "test" } else { "tests" };
    let line2 = if hpgl {
        if m.sets.is_empty() {
            "No sets".to_owned()
        } else if !tests_shown {
            format!("{} {}", m.sets.len(), sets(m.sets.len()))
        } else {
            format!(
                "{} {} · {} {}",
                m.sets.len(),
                sets(m.sets.len()),
                m.tests.len(),
                tests(m.tests.len())
            )
        }
    } else if m.design_space_setting.is_empty() {
        "No Design Space setting".to_owned()
    } else {
        m.design_space_setting.clone()
    };
    json!({
        "id": m.id,
        "name": m.name,
        "damaged": false,
        "line2": line2,
        "thickness": m.thickness.map(curvyo_cutter_core::Thickness::text),
        "setting": m.design_space_setting,
        "sets": m.sets.iter().map(|s| json!({
            "tool": s.tool.key(),
            "label": s.tool.label(),
            "kind": s.tool.kind().key(),
            "pressure": s.pressure.get(),
            "speed": s.speed.get(),
            "passes": s.passes.get(),
            "source": s.source.text(),
        })).collect::<Vec<_>>(),
        "freeTools": MaterialTool::HPGL.iter().filter(|t| m.set_of(**t).is_none()).map(|t| json!({
            "tool": t.key(),
            "label": t.label(),
            "kind": t.kind().key(),
        })).collect::<Vec<_>>(),
        "tests": m.tests.iter().map(|t| json!({
            "id": t.id,
            "line": format!(
                "{} cells, {} to {} %, {} mm/s, {} ×",
                t.cells, t.pressure_from.get(), t.pressure_to.get(), t.speed.get(), t.passes.get()
            ),
        })).collect::<Vec<_>>(),
    })
}
