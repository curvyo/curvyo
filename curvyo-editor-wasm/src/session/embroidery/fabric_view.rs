//! What the panel shows of fabrics (`specs/0160-embroidery` criteria 94 to 100, `ux-notes.md`
//! 22): the Fabrics tab's rows, the page's Fabric pick with its state, and an operation row's
//! fabric values and overrides.

use curvyo_embroidery_core::{
    FABRIC_BUILTINS, Fabric, FabricValues, OpKind, Stabiliser, fabric_fields, fabric_line,
    fabric_value,
};
use serde_json::{Value, json};

use super::super::Session;
use super::EmbroideryPage;

/// "0.40 mm".
fn mm(value: f64) -> String {
    format!("{value:.2} mm")
}

/// The stored values of `v` by the keys the tab edits.
fn values_json(v: &FabricValues) -> Value {
    json!({
        "fill_density_mm": v.fill_density.mm(),
        "satin_density_mm": v.satin_density.mm(),
        "pull_comp_mm": v.pull_comp.mm(),
        "fill_underlay": v.fill_underlay,
        "centre_walk": v.satin_underlay.centre_walk,
        "contour": v.satin_underlay.contour,
        "zigzag": v.satin_underlay.zigzag,
        "stabiliser": v.stabiliser.key(),
        "topping": v.topping,
    })
}

/// A row's line 2 (UX 22.1): "Cut-away · fill 0.40 mm · satin 0.40 mm".
fn line2(v: &FabricValues) -> String {
    let stabiliser = match v.stabiliser {
        Stabiliser::None => "No stabiliser",
        s => s.label(),
    };
    format!(
        "{stabiliser} · fill {} · satin {}",
        mm(v.fill_density.mm()),
        mm(v.satin_density.mm())
    )
}

/// A built-in's plain lines (UX 22.2).
fn plain_lines(v: &FabricValues) -> Vec<[String; 2]> {
    let on = |b: bool| if b { "On" } else { "Off" }.to_owned();
    vec![
        ["Fill density".to_owned(), mm(v.fill_density.mm())],
        ["Satin density".to_owned(), mm(v.satin_density.mm())],
        ["Pull compensation".to_owned(), mm(v.pull_comp.mm())],
        ["Fill underlay".to_owned(), on(v.fill_underlay)],
        ["Satin underlay".to_owned(), v.satin_underlay_text()],
        ["Stabiliser".to_owned(), v.stabiliser.label().to_owned()],
        ["Topping".to_owned(), on(v.topping)],
    ]
}

fn row(fabric: &Fabric, builtin: bool) -> Value {
    json!({
        "id": fabric.id,
        "name": fabric.name,
        "builtin": builtin,
        "line2": line2(&fabric.values),
        "values": values_json(&fabric.values),
        "lines": plain_lines(&fabric.values),
    })
}

impl Session {
    /// The Fabrics tab (criteria 94 to 96, 101): the built-ins, the maker's own, then each
    /// damaged or newer record once with its reason, as `{ "rows": [...] }`.
    #[must_use]
    pub fn fabrics_view_json(&self) -> String {
        let library = &self.manufacturing.embroidery.fabrics;
        let mut rows: Vec<Value> = FABRIC_BUILTINS
            .iter()
            .map(|b| row(&b.fabric(), true))
            .collect();
        rows.extend(self.ordered_fabrics().into_iter().map(|f| row(f, false)));
        rows.extend(library.skipped.iter().map(|s| {
            json!({
                "id": s.id,
                "name": "Damaged fabric",
                "builtin": false,
                "damaged": true,
                "line2": s.reason,
            })
        }));
        json!({ "rows": rows }).to_string()
    }

    /// The page's Fabric pick and its state (criteria 97, 99, 100, UX 22.3, 22.5).
    pub(in crate::session) fn page_fabric_view(&self, page: &EmbroideryPage) -> Value {
        let options: Vec<Value> = self
            .pickable_fabrics()
            .iter()
            .map(|f| json!({ "id": f.id, "name": f.name }))
            .collect();
        let chosen = page.fabric.as_ref().map(|f| {
            let current = f.current();
            json!({
                "id": current.id,
                "name": current.name,
                "missing": f.live.is_none(),
                "line": fabric_line(&current),
            })
        });
        json!({ "chosen": chosen, "options": options })
    }

    /// An operation row's fabric part (criterion 98, UX 22.4): the fabric's value of each field
    /// it sets and the keys the operation typed; `null` without a fabric or for a line stitch.
    pub(in crate::session) fn row_fabric_view(
        page: &EmbroideryPage,
        kind: OpKind,
        op: &curvyo_document_core::OperationSnapshot,
    ) -> Value {
        let (Some(fabric), fields) = (&page.fabric, fabric_fields(kind)) else {
            return Value::Null;
        };
        if fields.is_empty() {
            return Value::Null;
        }
        let values = fabric.values();
        let of: serde_json::Map<String, Value> = fields
            .iter()
            .filter_map(|&f| Some((f.key().to_owned(), fabric_value(f, &values)?)))
            .collect();
        let typed: Vec<&str> = EmbroideryPage::overrides_of(kind, op)
            .iter()
            .map(|f| f.key())
            .collect();
        json!({ "values": of, "typed": typed })
    }
}
