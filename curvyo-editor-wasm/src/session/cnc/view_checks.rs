//! The checks and plain lines of the CNC view (`specs/0161-cnc-output` criteria 64, 126, 127,
//! 133, 134, 140): what blocks Export and Send and what only warns.

use curvyo_cnc_core::{
    OpKind, Tool, covered_paths_text, gone_text, larger_holes_text, number, plunge_line,
    uncut_middle_text,
};
use serde_json::{Value, json};

use super::CncPage;
use super::job::CncJobView;
use super::view_text::items;

/// The checks of what each running operation made of its items: too narrow (blocks), larger
/// than the drill, wider than the V-bit reaches, covered by tabs and open paths (warn).
fn report_checks(page: &CncPage, job: &CncJobView, out: &mut Vec<Value>) {
    let block = |text: String, op: Option<String>| json!({"severity": "block", "text": text, "items": [], "operation": op});
    for (plan_op, report) in job.job.reports.iter().enumerate() {
        let op = &page.operations[job.list_index[plan_op]];
        if report.too_narrow > 0 {
            let verb = if report.too_narrow == 1 { "is" } else { "are" };
            out.push(block(
                format!(
                    "{}: {} {verb} too narrow for this tool.",
                    op.name,
                    items(report.too_narrow)
                ),
                Some(op.id.full_id()),
            ));
        }
        let nodes = job
            .item_nodes
            .get(plan_op)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut warn = |indices: &[usize], text: String| {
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
                "text": text,
                "items": selected,
                "operation": op.id.full_id(),
            }));
        };
        if !report.larger.is_empty() {
            warn(&report.larger, larger_holes_text(report.larger.len()));
        }
        if !report.uncut.is_empty() {
            warn(&report.uncut, uncut_middle_text(report.uncut.len()));
        }
        if !report.covered.is_empty() {
            warn(&report.covered, covered_paths_text(report.covered.len()));
        }
        if !report.gone.is_empty() {
            warn(&report.gone, gone_text(&op.name, report.gone.len()));
        }
        if report.open > 0 {
            let noun = if report.open == 1 {
                "open path is"
            } else {
                "open paths are"
            };
            out.push(json!({
                "severity": "warn",
                "text": format!("{}: {} {noun} not milled.", op.name, report.open),
                "items": [],
                "operation": op.id.full_id(),
            }));
        }
    }
}

/// The output group's plain lines of the Plunge Pockets (criterion 140).
pub(super) fn plunge_notes(page: &CncPage, job: &CncJobView) -> Vec<String> {
    job.job
        .reports
        .iter()
        .enumerate()
        .filter(|(_, r)| r.holes > 0)
        .map(|(plan_op, r)| {
            let op = &page.operations[job.list_index[plan_op]];
            plunge_line(&op.name, r.holes, r.finish_engagement)
        })
        .collect()
}

/// The warn checks of the V-carves whose Max depth passes their bit's cutting length (criteria
/// 133, 134): never a block, and the stored value is never rewritten.
fn deeper_checks(page: &CncPage, out: &mut Vec<Value>) {
    for op in &page.operations {
        if CncPage::kind_of(op) != Some(OpKind::VCarve) {
            continue;
        }
        let (s, _) = page.settings_of(op);
        let Some(cut) = page
            .tools
            .iter()
            .find(|t| t.id == s.tool)
            .and_then(Tool::cutting_depth)
        else {
            continue;
        };
        if s.depth.get() > cut + 1e-9 {
            out.push(json!({
                "severity": "warn",
                "text": curvyo_cnc_core::deeper_than_bit_text(&op.name, s.depth.get(), cut, s.go_deeper),
                "items": [],
                "operation": op.id.full_id(),
            }));
        }
    }
}

/// Every check of the page: blocks first, then warnings, in a fixed order.
pub(super) fn checks(page: &CncPage, job: &CncJobView) -> Vec<Value> {
    let mut out = Vec::new();
    let block = |text: String, items: &[curvyo_document_core::NodeId], op: Option<String>| json!({"severity": "block", "text": text, "items": items, "operation": op});
    let n = job.outside_page.len();
    if n > 0 {
        let verb = if n == 1 { "lies" } else { "lie" };
        out.push(block(
            format!(
                "{} {verb} outside the {} × {} mm work area.",
                items(n),
                super::super::machines::number(page.page.size.width.as_mm()),
                super::super::machines::number(page.page.size.height.as_mm())
            ),
            &job.outside_page,
            None,
        ));
    }
    let v = &page.copy.values;
    let area = format!(
        "{} × {} mm",
        number(v.work_area.width.as_mm()),
        number(v.work_area.height.as_mm())
    );
    for &l in &job.outside_area {
        let op = &page.operations[l];
        out.push(block(
            format!("{} leaves the {area} work area.", op.name),
            &[],
            Some(op.id.full_id()),
        ));
    }
    for &l in &job.no_tool {
        let op = &page.operations[l];
        out.push(block(
            format!("{} needs a V-bit. Add one in the Tools tab.", op.name),
            &[],
            Some(op.id.full_id()),
        ));
    }
    // Criterion 126: a Depth past the stock's allowance blocks; criterion 127 only warns.
    for &(l, by) in &job.into_bed {
        let op = &page.operations[l];
        out.push(block(
            curvyo_cnc_core::into_bed_text(&op.name, by),
            &[],
            Some(op.id.full_id()),
        ));
    }
    for &l in &job.outside_stock {
        let op = &page.operations[l];
        out.push(json!({"severity": "warn", "text": curvyo_cnc_core::outside_stock_text(&op.name), "items": [], "operation": op.id.full_id()}));
    }
    // `specs/5mrn-cnc-stock-on-canvas` ST1: an older build opened the stock into a subpath.
    if page.stock_facts.not_closed {
        out.push(json!({"severity": "warn", "text": super::stock::NOT_CLOSED_TEXT, "items": []}));
    }
    report_checks(page, job, &mut out);
    super::flat_view::skip_checks(page, job, &mut out);
    deeper_checks(page, &mut out);
    super::pass_view::pass_checks(page, &mut out);
    // Criterion 64 and CN22: the page's Material and the spindle speed, warnings only.
    for (text, operation) in page.numbers_checks() {
        out.push(json!({"severity": "warn", "text": text, "items": [], "operation": operation}));
    }
    if job.is_empty() {
        out.push(block(
            "Nothing runs. Assign items to an operation.".to_owned(),
            &[],
            None,
        ));
    }
    if page.copy.id.as_deref() == Some(curvyo_cnc_core::GENERIC_GRBL_ROUTER.id) {
        out.push(json!({
            "severity": "warn",
            "text": format!("The machine is {}; its limits may not match yours.", v.name),
            "items": [],
            "operation": null,
        }));
    }
    out
}
