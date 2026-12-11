//! The active CNC page as JSON for the front end (`specs/0161-cnc-output` criteria 1 to 12, 18,
//! 19, `ux-notes.md` 3 to 8): machine, tools, operations, checks, total, play, Export and
//! Send.

use curvyo_cnc_core::{
    BUILTINS, FluteForm, OpKind, Side, Tool, ToolKind, covered_paths_text, gone_text,
    larger_holes_text, number, plunge_line, uncut_middle_text,
};
use serde_json::{Value, json};

use super::super::Session;
use super::CncPage;
use super::draw::head_at;
use super::job::CncJobView;
use super::operations::CncPress;
use super::pocket_view::{pocket_line3, pocket_numbers};

fn items(n: usize) -> String {
    if n == 1 {
        "1 item".to_owned()
    } else {
        format!("{n} items")
    }
}

/// "7 min 40 s", "12 s".
pub(in crate::session) fn duration(seconds: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a run time is finite and positive, far below u64::MAX seconds
    let s = seconds.max(0.0).ceil() as u64;
    match (s / 60, s % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}

/// `n` with a comma every three digits.
pub(super) fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The flute words of a tool's folded line (`specs/hhhm-cnc-materials` UX 5): "2 flutes, upcut,
/// no centre cut"; a V-bit and a drill name their flutes only when they are not 2.
fn flute_words(t: &Tool) -> Option<String> {
    let mut words = Vec::new();
    if matches!(t.kind, ToolKind::Flat | ToolKind::Ball) || t.flutes.get() != 2 {
        let n = t.flutes.get();
        words.push(format!("{n} flute{}", if n == 1 { "" } else { "s" }));
    }
    match t.flute_form {
        FluteForm::Straight => {}
        FluteForm::SpiralUp => words.push("upcut".to_owned()),
        FluteForm::SpiralDown => words.push("downcut".to_owned()),
    }
    if t.kind == ToolKind::Flat && !t.centre_cutting {
        words.push("no centre cut".to_owned());
    }
    (!words.is_empty()).then(|| words.join(", "))
}

pub(super) fn tool_line(t: &Tool) -> String {
    let flutes = flute_words(t);
    if t.kind == ToolKind::VBit {
        let head = format!("{}°", t.angle.get());
        let head = flutes.map_or(head.clone(), |f| format!("{head} · {f}"));
        return format!(
            "{head} · tip {} mm · {} mm/min · {} rpm",
            number(t.tip.get()),
            number(t.feed.get()),
            grouped(t.rpm.get())
        );
    }
    if t.kind == ToolKind::Drill {
        let head = flutes.map_or_else(String::new, |f| format!("{f} · "));
        return format!(
            "{head}{} mm/min plunge · {} rpm",
            number(t.plunge.get()),
            grouped(t.rpm.get())
        );
    }
    format!(
        "{} · {} mm/min · {} rpm · {} mm down",
        flutes.unwrap_or_default(),
        number(t.feed.get()),
        grouped(t.rpm.get()),
        number(t.step_down.get())
    )
}

/// " · peck 2 of 3" while the head at move `index` is in a Drill (UX 18.4), else empty.
fn peck_text(job: &CncJobView, index: usize) -> String {
    let moves = &job.job.moves;
    let Some(op) = moves.get(index).map(|m| m.operation) else {
        return String::new();
    };
    if job.kinds.get(op) != Some(&OpKind::Drill) {
        return String::new();
    }
    let peck = moves[..=index]
        .iter()
        .rev()
        .take_while(|m| m.operation == op)
        .find(|m| m.pass > 0)
        .map_or(1, |m| m.pass);
    let of = job.job.reports.get(op).map_or(1, |r| r.passes);
    format!(" · peck {peck} of {of}")
}

/// The total: "About 7 min 40 s", then " + 2 tool changes" (criterion 77: the planner counts
/// the moves only).
fn total_time(job: &CncJobView) -> String {
    let time = format!("About {}", duration(job.total.get()));
    match job.job.changes() {
        0 => time,
        1 => format!("{time} + 1 tool change"),
        n => format!("{time} + {n} tool changes"),
    }
}

/// The play readout at `t` seconds (UX 7, 18.4): "2 min 3 s of 7 min 40 s · Z −5.00 mm", with
/// " · peck 2 of 3" while the head is in a Drill.
pub(in crate::session) fn play_readout(job: &CncJobView, t: Option<f64>) -> Value {
    let total = job.total.get();
    let t = t.unwrap_or(total).clamp(0.0, total);
    let head = head_at(job, t);
    let z = head.map_or_else(
        || job.job.moves.last().map_or(0.0, |m| m.to.z()),
        |(_, w)| w.z(),
    );
    let peck = head.map_or_else(String::new, |(index, _)| peck_text(job, index));
    // Criterion 154: the readout names the pass the head is in, "Pocket 1, Edge".
    let pass = head
        .and_then(|(index, _)| job.job.moves.get(index))
        .and_then(|m| job.labels.get(m.operation).cloned().flatten())
        .map_or_else(String::new, |label| format!(" · {label}"));
    let z_text = format!("{z:.2}").replace('-', "−");
    json!({
        "position": t,
        "length": total,
        "text": format!("{} of {} · Z {z_text} mm{peck}{pass}", duration(t), duration(total)),
    })
}

impl Session {
    /// The active CNC page's view; `null` on another page.
    #[must_use]
    pub fn cnc_view_json(&self) -> String {
        self.cnc_view()
            .map_or_else(|| "null".to_owned(), |v| v.to_string())
    }

    /// The machine list of Add page with CNC (criterion 1): every CNC profile with its page
    /// size, the Generic GRBL router chosen.
    #[must_use]
    pub fn cnc_profiles_json(&self) -> String {
        let profiles = self.cnc_profiles();
        let chosen = self.preselected_machine(
            curvyo_cnc_core::PROCESS_ID,
            profiles.iter().map(|p| p.id.as_str()),
            curvyo_cnc_core::DEFAULT_BUILTIN.id,
        );
        let rows: Vec<Value> = profiles
            .iter()
            .map(|p| {
                let size = p.values.work_area;
                json!({
                    "id": p.id,
                    "name": p.values.name,
                    "width": size.width.as_mm(),
                    "height": size.height.as_mm(),
                    "chosen": p.id == chosen,
                })
            })
            .collect();
        Value::Array(rows).to_string()
    }

    /// Moves the play position to `seconds` of the planner's time (session state, no step); the
    /// readout there.
    pub fn set_cnc_play(&mut self, seconds: f64) -> String {
        let Some(page) = self.active_cnc() else {
            return "null".to_owned();
        };
        let job = self.cnc_job(&page, super::job::CncBuild::Cached);
        let t = seconds.clamp(0.0, job.total.get());
        self.manufacturing.cnc.play = Some(t);
        play_readout(&job, Some(t)).to_string()
    }

    /// The view as a value, `None` on another page.
    pub(in crate::session) fn cnc_view(&self) -> Option<Value> {
        let page = self.active_cnc()?;
        let job = self.cnc_job(&page, super::job::CncBuild::Cached);
        let v = &page.copy.values;
        let format = v.output_format;
        let builtin = page
            .copy
            .id
            .as_deref()
            .is_none_or(|id| BUILTINS.iter().any(|b| b.id == id));
        let record = self.cnc_record();
        let profiles: Vec<Value> = self
            .cnc_profiles()
            .iter()
            .map(|p| json!({"id": p.id, "name": p.values.name, "builtin": BUILTINS.iter().any(|b| b.id == p.id)}))
            .collect();
        let tools = self.cnc_tool_rows(&page);
        let mut checks = checks(&page, &job);
        // Criterion 110: the map's warnings, once it is built.
        checks.extend(self.cnc_material_checks(&page, &job));
        let material = self.cnc_material_on(&page);
        let (cut, rapid) = job.lengths();
        let passes: u32 = job
            .job
            .reports
            .iter()
            .map(|r| r.passes * u32::try_from(r.loops).unwrap_or(0))
            .sum();
        // Criteria 140, 154: the Plunge Pockets' and the multi-pass Pockets' plain lines.
        let notes = [
            plunge_notes(&page, &job),
            super::pass_view::pass_notes(&page),
        ]
        .concat();
        // A multi-pass Pocket's units are one operation of the list.
        let lists: std::collections::BTreeSet<usize> = job.list_index.iter().copied().collect();
        let runs = lists.len();
        let total_items: usize = lists.iter().map(|&l| job.counts[l]).sum();
        Some(json!({
            "id": page.id.full_id(),
            "page": page.page.id,
            "profile": {
                "id": page.copy.id,
                "name": v.name,
                "builtin": builtin,
                "output": format.label(),
                "workArea": format!("{} × {} mm", number(v.work_area.width.as_mm()), number(v.work_area.height.as_mm())),
                "zTravel": v.z_travel.as_mm(),
                "spindleMax": v.spindle_max.get(),
                "safeHeight": v.safe_height.as_mm(),
                "connector": record.map(|r| r.values.connection.connector_address),
            },
            "profiles": profiles,
            "tools": tools,
            "materials": self.cnc_material_rows(&page),
            "operations": rows(&page, &job),
            "kinds": kinds(&page),
            "checks": checks,
            "total": {
                "time": (!job.is_empty()).then(|| total_time(&job)),
                "runs": format!("Runs {runs} {}, {}.", if runs == 1 { "operation" } else { "operations" }, items(total_items)),
                "lengths": format!("Cut {:.2} m · rapid {:.2} m · {passes} {}", cut / 1000.0, rapid / 1000.0, if passes == 1 { "pass" } else { "passes" }),
            },
            "machineLine": format!("{} · {}", v.name, format.label()),
            // Criterion 140 (UX 28.2): a plain line per Plunge Pocket under the machine line.
            "notes": notes,
            "exportAllowed": !job.blocked(),
            "fileType": format.file_type(),
            "toolpath": self.toolpath_view_pressed(page.id),
            "play": play_readout(&job, self.manufacturing.cnc.play),
            "toolLine": super::tool_order::tool_line(&page, &job, self.manufacturing.cnc.play),
            // Criteria 106, 109: the Material toggle, its busy look and the removed volume.
            "material": {
                "on": material,
                "building": self.cnc_material_building(),
                "threeD": self.cnc_3d_on_page(&page),
                "removed": if material { self.cnc_removed_text(&job) } else { None },
            },
            "toolOrder": super::tool_order::tool_order_view(&page, &job),
            // Criterion 92: absent on Mach3, Mach4 and LinuxCNC pages (`cnc_connector`).
            "send": self.cnc_connector().map(|(id, address)| {
                // `0161` criterion 101: greyed with the connector's mode as its cause.
                let cause = self.send_shape_cause(crate::session::output::SendShape::SPINDLE);
                json!({"profileId": id, "address": address, "enabled": !job.blocked() && cause.is_none(), "cause": cause})
            }),
            // Criterion 20: damaged values read as their defaults, with a notice.
            "notice": (page.damaged + job.damaged > 0)
                .then_some("Some stored values could not be read and show their defaults."),
        }))
    }
}

/// The Select-bar buttons (criterion 33): Profile outside, inside and on the line, Pocket,
/// Drill, each with what a press does.
fn kinds(page: &CncPage) -> Vec<Value> {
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

pub(super) fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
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

fn rows(page: &CncPage, job: &CncJobView) -> Vec<Value> {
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
fn plunge_notes(page: &CncPage, job: &CncJobView) -> Vec<String> {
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

fn checks(page: &CncPage, job: &CncJobView) -> Vec<Value> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_as_the_ux_notes_write_them() {
        assert_eq!(duration(460.0), "7 min 40 s");
        assert_eq!(duration(12.0), "12 s");
        assert_eq!(grouped(12_000), "12,000");
        assert_eq!(
            tool_line(&Tool::default_with_id("t")),
            "2 flutes · 800 mm/min · 12,000 rpm · 1 mm down"
        );
    }
}
