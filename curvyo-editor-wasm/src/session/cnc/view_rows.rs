//! The operation rows of the CNC view (`specs/0161-cnc-output` criteria 33, 72, `ux-notes.md`
//! 6.2, 18.6, 19.4, 21.1): each row's lines, numbers and tool picks, and the Select-bar buttons.

use curvyo_cnc_core::{OpKind, Side, Tool, number};
use serde_json::{Value, json};

use super::CncPage;
use super::job::CncJobView;
use super::operations::CncPress;
use super::pocket_view::{pocket_line3, pocket_numbers};
use super::view_text::{duration, items, plural, tool_line};

/// The Select-bar buttons (criterion 33): Profile outside, inside and on the line, Pocket,
/// Drill, each with what a press does.
pub(super) fn kinds(page: &CncPage) -> Vec<Value> {
    let presses = Side::ALL
        .iter()
        .map(|&side| {
            (
                format!("profile_{}", side.key()),
                format!("Profile {}", side.label().to_lowercase()),
                CncPress::Profile(side),
            )
        })
        .chain(
            [
                OpKind::Pocket,
                OpKind::Drill,
                OpKind::VCarve,
                OpKind::Face,
                OpKind::Bore,
                OpKind::Chamfer,
                OpKind::Dogbone,
            ]
            .map(|kind| {
                (
                    kind.key().to_owned(),
                    kind.label().to_owned(),
                    CncPress::Kind(kind),
                )
            }),
        );
    presses
        .map(|(key, label, press)| {
            json!({
                "kind": key,
                "label": label,
                "description": page.last_of(press).map_or_else(
                    || format!("Creates {}", page.next_name(press.kind())),
                    |op| format!("Assigns to {}", op.name),
                ),
            })
        })
        .collect()
}

/// The Select-bar key of a row (`profile_outside`, `pocket`, ...), `None` for an unknown kind.
fn row_key(kind: Option<OpKind>, side: Side) -> Option<String> {
    kind.map(|kind| match kind {
        OpKind::Profile => format!("profile_{}", side.key()),
        other => other.key().to_owned(),
    })
}

/// A row's lines 2 and 3 (UX 6.2, 18.6, 19.4): kind, side and items; the tool and numbers.
fn row_lines(
    kind: Option<OpKind>,
    s: &curvyo_cnc_core::OperationSettings,
    tool: &Tool,
    count: usize,
) -> (String, String) {
    let passes = s.passes(tool);
    let feed = s.feed.unwrap_or(tool.feed);
    let typed = if s.feed.is_some() { " typed" } else { "" };
    let diameter = number(tool.diameter.get());
    let depth = number(s.depth.get());
    let pass_word = plural(passes, "pass", "passes");
    match kind {
        Some(OpKind::Profile) => (
            format!("Profile · {} · {}", s.side.label(), items(count)),
            format!(
                "Ø {diameter} mm, {depth} mm deep, {pass_word}, {} mm/min{typed}",
                number(feed.get())
            ),
        ),
        // UX 30.1: a multi-pass Pocket names its passes and tools, not one tool's numbers.
        Some(OpKind::Pocket) if !s.passes.is_empty() => (
            format!("Pocket · {}", items(count)),
            super::pass_view::passes_line3(s, &depth),
        ),
        Some(OpKind::Pocket) => (
            format!("Pocket · {}", items(count)),
            pocket_line3(s, &diameter, &depth, passes),
        ),
        Some(OpKind::Drill) => (
            format!("Drill · {}", items(count)),
            if s.peck.um() == 0 {
                format!("Ø {diameter} mm, {depth} mm deep, no peck")
            } else {
                format!(
                    "Ø {diameter} mm, {depth} mm deep, peck {} mm",
                    number(s.peck.get())
                )
            },
        ),
        Some(OpKind::VCarve) => (
            format!("V-carve · {}", items(count)),
            // UX 27.2 (N55): while the switch lets it pass the bit's cutting length.
            if s.go_deeper
                && tool
                    .cutting_depth()
                    .is_some_and(|cut| s.depth.get() > cut + 1e-9)
            {
                format!("{}, max {depth} mm, deeper than the bit", tool.name())
            } else {
                format!("{}, max {depth} mm", tool.name())
            },
        ),
        Some(kind) => {
            super::flat_view::flat_lines(kind, s, tool, &items(count)).unwrap_or_default()
        }
        None => ("Unknown kind".to_owned(), String::new()),
    }
}

/// Line 3 of a row whose tool runs as T`number`: "T2 · Drill 3 mm" in place of the "Ø" value,
/// the rest kept (criterion 72, UX 21.1).
fn numbered(line3: &str, tool: &Tool, number: usize) -> String {
    let name = tool.name();
    // A V-carve's line 3 starts with the tool's name, the others with "Ø 3.175 mm,".
    let rest = line3
        .strip_prefix(&name)
        .or_else(|| line3.split_once(',').map(|(_, rest)| rest))
        .map(|rest| rest.trim_start_matches(',').trim_start())
        .unwrap_or_default();
    if rest.is_empty() {
        format!("T{number} · {name}")
    } else {
        format!("T{number} · {name}, {rest}")
    }
}

/// The numbers only operations of `kind` (at `index` in the list) have, into `put`.
fn kind_numbers(
    page: &CncPage,
    job: &CncJobView,
    (index, kind): (usize, Option<OpKind>),
    s: &curvyo_cnc_core::OperationSettings,
    put: &mut impl FnMut(&str, Value),
) {
    match kind {
        Some(OpKind::Profile) => {
            put("side", Value::from(s.side.key()));
            put("tab_count", Value::from(s.tab_count.get()));
            put("tab_width_mm", Value::from(s.tab_width.get()));
            put("tab_height_mm", Value::from(s.tab_height.get()));
            put("tab_skip_inner", Value::from(s.tab_skip_inner));
            put(
                "tabsPlaced",
                job.placed
                    .get(index)
                    .cloned()
                    .flatten()
                    .map_or(Value::Null, Value::from),
            );
        }
        Some(OpKind::Pocket) => {
            pocket_numbers(s.pocket, put);
            put(
                "passList",
                Value::from(super::pass_view::pass_rows(page, s)),
            );
        }
        Some(OpKind::Drill) => put("peck_mm", Value::from(s.peck.get())),
        Some(OpKind::VCarve) => {
            put("max_depth_mm", Value::from(s.depth.get()));
            // The Max depth bar ends at the bit's cutting length unless the maker
            // may go deeper (criteria 133, 134).
            put("go_deeper", Value::from(s.go_deeper));
            put(
                "maxDepth",
                Value::from(s.depth_limit(&page.tools, page.depth_limit_mm())),
            );
        }
        Some(OpKind::Face | OpKind::Bore | OpKind::Chamfer | OpKind::Dogbone) => {
            super::flat_view::flat_numbers(page, s, put);
        }
        None => {}
    }
}

/// The rows of the page's operations, in list order.
pub(super) fn rows(page: &CncPage, job: &CncJobView) -> Vec<Value> {
    let numbers = super::tool_order::tool_numbers(&job.job);
    page.operations
        .iter()
        .enumerate()
        .map(|(index, op)| {
            let kind = CncPage::kind_of(op);
            let (s, _) = page.settings_of(op);
            let op_numbers = page.operation_numbers(&s);
            let tool = &op_numbers.tool;
            let count = job.counts.get(index).copied().unwrap_or(0);
            let plan_op = job.list_index.iter().position(|&l| l == index);
            // A multi-pass Pocket runs as several job operations: their times add up.
            let seconds: f64 = (0..job.list_index.len())
                .filter(|&op| job.list_index[op] == index)
                .map(|op| job.operation_seconds(op))
                .sum();
            let passes = s.passes(tool);
            let feed = s.feed.unwrap_or(tool.feed);
            let plunge = s.plunge.unwrap_or(tool.plunge);
            let (line2, mut line3) = row_lines(kind, &s, tool, count);
            if let Some((_, number)) = plan_op
                .filter(|_| s.passes.is_empty())
                .and_then(|op| job.tool_ids.get(op))
                .and_then(|id| numbers.iter().find(|(n, _)| n == id))
            {
                line3 = numbered(&line3, tool, *number);
            }
            let mut numbers = json!({
                "depth_mm": s.depth.get(),
                "tool": s.tool,
                "plunge_mm_min": plunge.get(),
                "plungeTyped": s.plunge.is_some(),
                "toolPlunge": tool.plunge.get(),
            });
            if let Some(map) = numbers.as_object_mut() {
                // Criteria 5, 6, 30: where each number comes from.
                map.extend(super::material_view::operation_sources(page, &s));
                let mut put = |key: &str, value: Value| {
                    map.insert(key.to_owned(), value);
                };
                kind_numbers(page, job, (index, kind), &s, &mut put);
                // Every kind but Drill has a Feed; Face, Drill and V-carve have no Direction strip.
                if kind != Some(OpKind::Drill) {
                    put("feed_mm_min", Value::from(feed.get()));
                    put("feedTyped", Value::from(s.feed.is_some()));
                    put("toolFeed", Value::from(tool.feed.get()));
                }
                if !matches!(kind, Some(OpKind::Drill | OpKind::VCarve | OpKind::Face)) {
                    put("direction", Value::from(s.direction.key()));
                }
            }
            let tools: Vec<Value> = kind.map_or_else(Vec::new, |kind| {
                page.tools
                    .iter()
                    .filter(|t| s.takes(t.kind) && kind.takes(t.kind))
                    // The `default` stand-in for the built-in Flat is no pick of its own.
                    .filter(|t| {
                        t.id != curvyo_cnc_core::DEFAULT_TOOL_ID
                            || page.copies.iter().any(|c| c.id == t.id)
                    })
                    .map(|t| json!({"id": t.id, "name": t.name(), "line2": tool_line(t), "kind": t.kind.key()}))
                    .collect()
            });
            json!({
                "id": op.id,
                "name": op.name,
                "number": index + 1,
                "kind": row_key(kind, s.side),
                "opKind": kind.map(OpKind::key),
                "line2": line2,
                "line3": line3,
                "time": (seconds > 0.0).then(|| duration(seconds)),
                "passes": if kind == Some(OpKind::Drill) { 0 } else { passes },
                "numbers": kind.map(|_| numbers),
                "tools": tools,
                "output": op.output,
                "unfolds": kind.is_some(),
            })
        })
        .collect()
}
