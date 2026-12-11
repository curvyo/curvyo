//! The rows of Face, Bore, Chamfer and Dogbone slot and their skip lines in the CNC view
//! (`specs/bn46-cnc-flat-and-round-operations/ux-notes.md` 3.2, 3.3, 5).

use curvyo_cnc_core::{Area, Entry, OpKind, OperationSettings, Skip, Tool, number, skip_text};
use serde_json::{Value, json};

use super::CncPage;
use super::job::CncJobView;
use super::view_text::plural;

/// Lines 2 and 3 of a row of `kind`, `None` for the four built kinds.
pub(super) fn flat_lines(
    kind: OpKind,
    s: &OperationSettings,
    tool: &Tool,
    items: &str,
) -> Option<(String, String)> {
    let diameter = number(tool.diameter.get());
    let depth = number(s.depth.get());
    let levels = plural(s.passes(tool), "level", "levels");
    let step = number(s.pocket.step_over.get());
    let plunge = if s.flat.entry == Entry::Plunge {
        ", plunge"
    } else {
        ""
    };
    let line3 = |extra: &str| {
        format!("\u{d8} {diameter} mm, {depth} mm deep, {levels}, {step} %{extra}{plunge}")
    };
    Some(match kind {
        OpKind::Face => {
            let angle = s.flat.angle.get();
            let angle = if angle > 0.0 {
                format!(", {}\u{b0}", number(angle))
            } else {
                String::new()
            };
            let place = if s.flat.area == Area::WorkArea {
                "Work area".to_owned()
            } else {
                items.to_owned()
            };
            (format!("Face \u{b7} {place}"), line3(&angle))
        }
        OpKind::Bore => {
            let leave = s.pocket.leave.get();
            let leave = if leave > 0.0 {
                format!(", leave {} mm", number(leave))
            } else {
                String::new()
            };
            (format!("Bore \u{b7} {items}"), line3(&leave))
        }
        OpKind::Chamfer => (
            format!("Chamfer \u{b7} {} \u{b7} {items}", s.side.label()),
            format!(
                "{}, {} mm wide, {depth} mm deep",
                tool.name(),
                number(s.flat.width_mm.get())
            ),
        ),
        OpKind::Dogbone => (
            format!("Dogbone slot \u{b7} {} \u{b7} {items}", style_label(s)),
            line3(""),
        ),
        _ => return None,
    })
}

fn style_label(s: &OperationSettings) -> &'static str {
    match s.flat.style {
        curvyo_cnc_core::Style::Inline => "Inline",
        curvyo_cnc_core::Style::Side => "Side",
        curvyo_cnc_core::Style::Minimal => "Minimal",
    }
}

/// The numbers a row of `kind` sends besides depth, tool and feeds: every stored choice, the
/// hidden ones (Ramp angle while Plunge) with their values kept.
pub(super) fn flat_numbers(
    page: &CncPage,
    s: &OperationSettings,
    put: &mut impl FnMut(&str, Value),
) {
    let mut keys = s.options();
    for key in ["depth_mm", "tool", "direction", "side"] {
        keys.remove(key);
    }
    for (key, value) in keys {
        put(&key, value);
    }
    put(
        "entries",
        Value::from(s.kind.entries().iter().map(|e| e.key()).collect::<Vec<_>>()),
    );
    if s.kind == OpKind::Chamfer {
        put("side", Value::from(s.side.key()));
        put("widthMax", Value::from(s.chamfer_limit(&page.tools)));
        put(
            "depthLine",
            Value::from(format!(
                "Depth {} mm, from the bit's angle",
                number(s.chamfer_depth_mm(&page.tools))
            )),
        );
    }
}

/// The warn checks of the skipped items of every running operation (criteria 3, 17, 26, 34, 45):
/// one line per operation and reason, at most 70 characters, the count selecting the items.
pub(super) fn skip_checks(page: &CncPage, job: &CncJobView, out: &mut Vec<Value>) {
    for (plan_op, report) in job.job.reports.iter().enumerate() {
        let op = &page.operations[job.list_index[plan_op]];
        let nodes = job
            .item_nodes
            .get(plan_op)
            .map(Vec::as_slice)
            .unwrap_or_default();
        for reason in [
            Skip::OpenPath,
            Skip::NotCircle,
            Skip::NoRoom,
            Skip::TooSmall,
            Skip::NotRectangle,
            Skip::Narrow,
        ] {
            let indices: Vec<usize> = report
                .skipped
                .iter()
                .filter(|(_, s)| *s == reason)
                .map(|(i, _)| *i)
                .collect();
            if indices.is_empty() {
                continue;
            }
            let mut selected: Vec<curvyo_document_core::NodeId> = Vec::new();
            for node in indices
                .iter()
                .filter_map(|&i| nodes.get(i).copied().flatten())
            {
                if !selected.contains(&node) {
                    selected.push(node);
                }
            }
            out.push(json!({
                "severity": "warn",
                "text": skip_text(&op.name, reason, indices.len()),
                "items": selected,
                "operation": op.id.full_id(),
            }));
        }
    }
}
