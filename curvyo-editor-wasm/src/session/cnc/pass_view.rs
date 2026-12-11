//! What the CNC view shows of a Pocket's passes (`specs/0161-cnc-output` criteria 151, 153, 154
//! and 158, `ux-notes.md` 30): the pass rows with their fields, line 3 of a multi-pass Pocket,
//! the output group's line and the warn checks.

use curvyo_cnc_core::{
    OpKind, OperationSettings, PassKind, Tool, ToolKind, into_edge, into_edge_text,
    needs_ball_text, number, passes_line,
};
use serde_json::{Value, json};

use super::CncPage;

/// `mm` with a true minus when negative (UX 29.1).
fn signed(mm: f64) -> String {
    if mm < 0.0 {
        format!("\u{2212}{}", number(-mm))
    } else {
        number(mm)
    }
}

/// A pass row's detail (UX 30.2): "Flat 10 mm · −0.5 mm" (the offset when not 0), or "Ball 6 mm
/// · R 3 mm" for an Edge radius pass.
fn detail(s: &OperationSettings, tool: &Tool) -> String {
    match s.pass_kind {
        PassKind::Edge if tool.kind == ToolKind::Ball => {
            format!("{} · R {} mm", tool.name(), number(tool.radius_mm()))
        }
        PassKind::Edge => tool.name(),
        PassKind::Clear if s.pocket.offset.get().abs() < 1e-9 => tool.name(),
        PassKind::Clear => format!("{} · {} mm", tool.name(), signed(s.pocket.offset.get())),
    }
}

/// The tools pass `s` may pick (criterion 158): ball end mills with their radius for an Edge
/// radius pass, else those a Pocket takes.
fn picks(page: &CncPage, s: &OperationSettings) -> Vec<Value> {
    page.tools
        .iter()
        .filter(|t| match s.pass_kind {
            PassKind::Edge => t.kind == ToolKind::Ball,
            PassKind::Clear => OpKind::Pocket.takes(t.kind),
        })
        .filter(|t| {
            t.id != curvyo_cnc_core::DEFAULT_TOOL_ID || page.copies.iter().any(|c| c.id == t.id)
        })
        .map(|t| {
            let line2 = if s.pass_kind == PassKind::Edge {
                format!("R {}", number(t.radius_mm()))
            } else {
                super::view_text::tool_line(t)
            };
            json!({"id": t.id, "name": t.name(), "line2": line2, "kind": t.kind.key()})
        })
        .collect()
}

/// The rows of the Pocket `s`'s passes (UX 30.2, 30.3): one per pass, pass 1 first, each with
/// its fields, its detail, the read-only edge radius line of an Edge radius pass with a ball end
/// mill and the tools it may pick.
pub(super) fn pass_rows(page: &CncPage, s: &OperationSettings) -> Vec<Value> {
    (0..=s.passes.len())
        .filter_map(|k| s.pass_settings(k).map(|p| (k, p)))
        .map(|(k, p)| {
            let tool = page.operation_numbers(&p).tool;
            let mut untyped = p.clone();
            untyped.step_down = None;
            let own = page.operation_numbers(&untyped).tool;
            let mut fields = serde_json::Map::new();
            p.pocket.write(&mut fields);
            let edge = (p.pass_kind == PassKind::Edge && tool.kind == ToolKind::Ball)
                .then(|| number(tool.radius_mm()));
            let mut put = |key: &str, value: Value| {
                fields.insert(key.to_owned(), value);
            };
            put("depth_mm", Value::from(p.depth.get()));
            put("step_down_mm", Value::from(tool.step_down.get()));
            put("stepDownTyped", Value::from(p.step_down.is_some()));
            put("toolStepDown", Value::from(own.step_down.get()));
            put(
                "feed_mm_min",
                Value::from(p.feed.unwrap_or(tool.feed).get()),
            );
            put("feedTyped", Value::from(p.feed.is_some()));
            put("toolFeed", Value::from(tool.feed.get()));
            put(
                "plunge_mm_min",
                Value::from(p.plunge.unwrap_or(tool.plunge).get()),
            );
            put("plungeTyped", Value::from(p.plunge.is_some()));
            put("toolPlunge", Value::from(tool.plunge.get()));
            json!({
                "index": k,
                "name": p.pass_name,
                "kind": p.pass_kind.key(),
                "tool": p.tool,
                "toolKind": tool.kind.key(),
                "detail": detail(&p, &tool),
                // UX 30.3: the radius and the Depth come from the ball, read-only.
                "edgeLine": edge.as_ref().map(|r| format!("Edge radius R {r} mm, from the tool")),
                "edgeDepth": edge.map(|r| format!("Depth {r} mm, from the tool")),
                // Pass 1's Depth is the operation's (shown on the operation's row).
                "depthOwn": k > 0 && p.pass_kind == PassKind::Clear,
                "maxDepth": s.depth.get(),
                "numbers": fields,
                "tools": picks(page, &p),
            })
        })
        .collect()
}

/// Line 3 of a multi-pass Pocket (UX 30.1): "3 passes, 2 tools, 10 mm deep".
pub(super) fn passes_line3(s: &OperationSettings, depth: &str) -> String {
    let tools = s.pass_tools();
    let noun = if tools == 1 { "tool" } else { "tools" };
    format!(
        "{} passes, {tools} {noun}, {depth} mm deep",
        s.passes.len() + 1
    )
}

/// The output group's plain line of each multi-pass Pocket with Output on (criterion 154):
/// "Pocket 1: 3 passes, 2 tools".
pub(super) fn pass_notes(page: &CncPage) -> Vec<String> {
    page.operations
        .iter()
        .filter(|op| op.output && CncPage::kind_of(op) == Some(OpKind::Pocket))
        .filter_map(|op| {
            let (s, _) = page.settings_of(op);
            (!s.passes.is_empty())
                .then(|| passes_line(&op.name, s.passes.len() + 1, s.pass_tools()))
        })
        .collect()
}

/// The warn checks of the passes (criterion 153, UX 30.4, N65): an Edge radius pass whose tool is
/// no ball end mill (skipped), a Clear pass that cuts into an earlier Edge radius pass's round.
pub(super) fn pass_checks(page: &CncPage, out: &mut Vec<Value>) {
    for op in &page.operations {
        if !op.output || CncPage::kind_of(op) != Some(OpKind::Pocket) {
            continue;
        }
        let (s, _) = page.settings_of(op);
        let passes = page.passes_of(&s);
        // UX 30.4: the pass name is the line's button, which opens the operation's row.
        let mut warn = |text: String, pass: &str| {
            out.push(json!({"severity": "warn", "text": text, "items": [], "operation": op.id.full_id(), "pass": {"name": pass, "operation": op.id}}));
        };
        for (p, tool) in &passes {
            if p.pass_kind == PassKind::Edge && tool.kind != ToolKind::Ball {
                warn(needs_ball_text(&op.name, &p.pass_name), &p.pass_name);
            }
        }
        for (index, r) in into_edge(&passes, s.depth) {
            let name = &passes[index].0.pass_name;
            warn(into_edge_text(&op.name, name, r), name);
        }
    }
}
