//! The active embroidery page as JSON for the front end (`specs/0160-embroidery` criteria 1 to 6,
//! 9, 12, 13, `ux-notes.md` 3 to 7): machine, operations, checks, total, play and Export.

use curvyo_embroidery_core::{
    BUILTINS, OpKind, Order, StitchKind, StitchPlan, TrimAfter, summarise,
};
use serde_json::{Value, json};

use super::super::Session;
use super::EmbroideryPage;
use super::job::EmbroideryJob;
use super::line3::{line3, line3_typed, mm};

/// "1 item", "3 items".
fn items(n: usize) -> String {
    if n == 1 {
        "1 item".to_owned()
    } else {
        format!("{n} items")
    }
}

/// "About 14 min 56 s", "About 12 s".
fn about(seconds: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a sewing time is finite and positive, far below u64::MAX seconds
    let s = seconds.max(0.0).ceil() as u64;
    match (s / 60, s % 60) {
        (0, s) => format!("About {s} s"),
        (m, 0) => format!("About {m} min"),
        (m, s) => format!("About {m} min {s} s"),
    }
}

/// `n` with a comma every three digits ("8,960").
fn grouped(n: usize) -> String {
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

/// The play readout at `position` of `plan` (UX 6.2): the needle points sewn, of all, and the
/// colour block with its thread.
pub(in crate::session) fn play_readout(plan: &StitchPlan, position: usize) -> Value {
    let position = position.min(plan.stitches.len());
    let sewn = plan.stitches[..position]
        .iter()
        .filter(|s| s.kind == StitchKind::Normal)
        .count();
    let total = plan
        .stitches
        .iter()
        .filter(|s| s.kind == StitchKind::Normal)
        .count();
    let changes = |upto: usize| {
        plan.stitches[..upto]
            .iter()
            .filter(|s| s.kind == StitchKind::ColourChange)
            .count()
    };
    let block = plan
        .blocks
        .iter()
        .rev()
        .find(|b| b.stitches.start < position.max(1))
        .or_else(|| plan.blocks.first());
    json!({
        "position": position,
        "length": plan.stitches.len(),
        "text": format!("{} of {}", grouped(sewn), grouped(total)),
        "colour": block.map(|b| b.thread.hex()),
        "colourText": format!("{} of {}", changes(position) + 1, changes(plan.stitches.len()) + 1),
    })
}

impl Session {
    /// The active embroidery page's view; `null` on another page.
    #[must_use]
    pub fn embroidery_view_json(&self) -> String {
        self.embroidery_view()
            .map_or_else(|| "null".to_owned(), |v| v.to_string())
    }

    /// The machine list of Add page with Embroidery (criterion 2): every embroidery profile with
    /// its page size, the W6 EU7 chosen, as `[{"id", "name", "width", "height", "chosen"}]`.
    #[must_use]
    pub fn embroidery_profiles_json(&self) -> String {
        let profiles = self.embroidery_profiles();
        let chosen = self.preselected_machine(
            curvyo_embroidery_core::PROCESS_ID,
            profiles.iter().map(|p| p.id.as_str()),
            curvyo_embroidery_core::DEFAULT_BUILTIN.id,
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
    fn embroidery_profile_choices(&self) -> Vec<Value> {
        self.embroidery_profiles()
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

    /// The Operations rows of `page`, with the item parts of the rows a selected item runs in.
    fn operation_rows(&self, page: &EmbroideryPage, job: &EmbroideryJob) -> Vec<Value> {
        let mut operations = rows(page, job, page.copy.values.speed.get());
        // `ux-notes.md` 21.7: a Circular row's item part, while a selected item runs in it.
        for (row, op) in operations.iter_mut().zip(&page.operations) {
            if row["kind"] == "circular" {
                row["itemCentre"] = self.item_centre_view(op.id).unwrap_or(Value::Null);
            }
            // `ux-notes.md` 23.2: the item part, while a selected item runs in the row.
            row["itemSewing"] = self.item_sewing_view(op.id).unwrap_or(Value::Null);
            if let Some(kind) = EmbroideryPage::kind_of(op) {
                self.pattern_row(kind, op, row);
            }
        }
        operations
    }

    /// The view as a value, `None` on another page.
    pub(in crate::session) fn embroidery_view(&self) -> Option<Value> {
        let page = self.active_embroidery()?;
        let job = self.embroidery_job(&page, super::job::PlanBuild::Cached);
        let values = &page.copy.values;
        let format = values.output_format;
        let profiles = self.embroidery_profile_choices();
        let checks = checks(&page, &job);
        let blocked = checks.iter().any(|c| c["severity"] == "block");
        let total = total(&page, &job);
        let position = self
            .manufacturing
            .embroidery
            .play
            .unwrap_or(job.plan.stitches.len());
        let operations = self.operation_rows(&page, &job);
        Some(json!({
            "id": page.id.full_id(),
            "page": page.page.id,
            "profile": {
                "id": page.copy.id,
                "name": values.name,
                "output": format.label(),
                "speed": values.speed.get(),
                "maxStitch": mm(values.max_stitch.mm()),
                "area": page.area.and_then(|i| page.copy.values.work_areas.get(i)).map(|a| a.name.clone()),
            },
            // Criterion 111, `ux-notes.md` 23.6.
            "trimOver": page.trim_over.mm(),
            "profiles": profiles,
            "fabric": self.page_fabric_view(&page),
            "operations": operations,
            "kinds": kinds_json(&page),
            "checks": checks,
            "total": total,
            "machineLine": format!("{} · {}", values.name, format.label()),
            "exportAllowed": !blocked && !job.is_empty(),
            "fileType": format.file_type(),
            "toolpath": self.toolpath_view_pressed(page.id),
            "play": play_readout(&job.plan, position),
            "stitchesPerSecond": f64::from(values.speed.get()) / 60.0,
            // Criterion 20: damaged values read as their defaults, with a notice.
            "notice": (page.copy_damaged + job.damaged + page.fabric.as_ref().map_or(0, |f| f.damaged) > 0)
                .then_some("Some stored values could not be read and show their defaults."),
        }))
    }

    /// The pattern parts of row `row` of operation `op` (`ux-notes.md` 26.3 to 26.7): the Motif
    /// row, a fill's Pattern group, a Tartan's sett and swatch colours, and line 3's pattern words.
    fn pattern_row(
        &self,
        kind: OpKind,
        op: &curvyo_document_core::OperationSnapshot,
        row: &mut Value,
    ) {
        let (patterns, _) = EmbroideryPage::patterns_of(kind, op);
        let read = self.object_read();
        let motif = patterns
            .motif_of(kind)
            .filter(|&id| read.get(id).is_some())
            .map(|id| json!({ "id": id, "name": curvyo_ui_core::object_name(&read, id) }));
        let takes_motif = kind == OpKind::PatternStitch || kind.takes_fill_pattern();
        if takes_motif {
            let targets = self.selection_targets().targets;
            let cause = match targets.as_slice() {
                [one] => self.motif_cause(kind, *one),
                _ => Some("Not one path selected"),
            };
            row["motif"] = motif.clone().unwrap_or(Value::Null);
            row["motifCause"] = cause.map_or(Value::Null, Value::from);
        }
        let line3 = row["line3"].as_str().unwrap_or_default().to_owned();
        match kind {
            OpKind::PatternStitch if motif.is_none() => {
                row["line3"] = json!("No motif: running stitch");
            }
            OpKind::Tartan => {
                let mut colours: Vec<String> = Vec::new();
                for stripe in &patterns.sett {
                    if !colours.contains(&stripe.thread.hex()) {
                        colours.push(stripe.thread.hex());
                    }
                }
                let n = colours.len();
                row["line3"] = json!(format!(
                    "{n} {}, {line3}",
                    if n == 1 { "colour" } else { "colours" }
                ));
                row["sett"] = patterns
                    .sett
                    .iter()
                    .map(|s| json!({ "colour": s.thread.hex(), "widthMm": s.width_mm }))
                    .collect();
                row["swatch"] = colours.into_iter().take(4).collect();
            }
            _ if kind.takes_fill_pattern() => {
                row["fillPattern"] = json!({
                    "spacingX": patterns.fill.spacing_x,
                    "spacingY": patterns.fill.spacing_y,
                    "mode": match patterns.fill.mode {
                        curvyo_embroidery_core::PatternMode::Add => "add",
                        curvyo_embroidery_core::PatternMode::Shift => "shift",
                    },
                });
                if motif.is_some() {
                    row["line3"] = json!(format!("{line3}, pattern"));
                }
            }
            _ => {}
        }
    }

    /// The play bar's arrow keys on an embroidery page (`0160` E11): moves the simulation
    /// `count` needle points (the readout's unit) on or back, past jumps, trims and the End
    /// record; the slider follows. Nothing on another page.
    pub fn step_embroidery_play(&mut self, count: i64) {
        let Some(page) = self.active_embroidery() else {
            return;
        };
        let job = self.embroidery_job(&page, super::job::PlanBuild::Cached);
        let stitches = &job.plan.stitches;
        let position = self
            .manufacturing
            .embroidery
            .play
            .unwrap_or(stitches.len())
            .min(stitches.len());
        let normal = |s: &&curvyo_embroidery_core::Stitch| s.kind == StitchKind::Normal;
        let sewn = stitches[..position].iter().filter(normal).count();
        let total = stitches.iter().filter(normal).count();
        let target = usize::try_from(
            i64::try_from(sewn)
                .unwrap_or(i64::MAX)
                .saturating_add(count),
        )
        .unwrap_or(0)
        .min(total);
        // The first position with `target` needle points sewn: just after the target-th one.
        let next = if target == 0 {
            0
        } else {
            stitches
                .iter()
                .enumerate()
                .filter(|(_, s)| s.kind == StitchKind::Normal)
                .nth(target - 1)
                .map_or(stitches.len(), |(i, _)| i + 1)
        };
        if stitches.is_empty() {
            return;
        }
        #[allow(clippy::cast_precision_loss)] // exact: far fewer stitches than 2^53
        let fraction = next as f64 / stitches.len() as f64;
        // The slider maps back to `next` exactly: `fraction × length` rounds to it.
        self.set_play_position(fraction);
    }

    /// Moves the simulation to `position` stitches of the list (criterion 13, session state, no
    /// step); the readout at the new position.
    pub fn set_embroidery_play(&mut self, position: usize) -> String {
        let Some(page) = self.active_embroidery() else {
            return "null".to_owned();
        };
        let job = self.embroidery_job(&page, super::job::PlanBuild::Cached);
        let position = position.min(job.plan.stitches.len());
        self.manufacturing.embroidery.play = Some(position);
        play_readout(&job.plan, position).to_string()
    }
}

/// The output group's total (UX 7): the time, the runs and the stitch line.
fn total(page: &EmbroideryPage, job: &EmbroideryJob) -> Value {
    let summary = summarise(&job.plan.stitches, page.copy.values.speed);
    let runs = page
        .operations
        .iter()
        .filter(|op| op.output && EmbroideryPage::kind_of(op).is_some())
        .count();
    let running: usize = job.counts.iter().sum();
    let plural = |n: usize, one: &'static str, many: &'static str| if n == 1 { one } else { many };
    json!({
        "time": (!job.is_empty()).then(|| about(summary.seconds)),
        "runs": format!("Runs {runs} {}, {}.", plural(runs, "operation", "operations"), items(running)),
        "stitches": format!(
            "{} stitches · {} {} · {} {} · thread {:.1} m",
            grouped(summary.stitches),
            summary.colours,
            plural(summary.colours, "colour", "colours"),
            summary.trims,
            plural(summary.trims, "trim", "trims"),
            summary.thread_mm / 1000.0
        ),
    })
}

fn rows(page: &EmbroideryPage, job: &EmbroideryJob, speed: u16) -> Vec<Value> {
    let mut previous = None;
    page.operations
        .iter()
        .enumerate()
        .map(|(index, op)| {
            let kind = EmbroideryPage::kind_of(op);
            let count = job.counts.get(index).copied().unwrap_or(0);
            let read = kind.map(|k| page.effective(k, op));
            let thread = read.map(|r| r.1.hex());
            let starts_colour = op.output && thread.is_some() && thread != previous;
            if op.output && thread.is_some() {
                previous.clone_from(&thread);
            }
            let plan_op = job.list_index.iter().position(|&l| l == index);
            let stitches = job
                .plan
                .blocks
                .iter()
                .filter(|b| Some(b.operation) == plan_op)
                .map(|b| {
                    job.plan.stitches[b.stitches.clone()]
                        .iter()
                        .filter(|s| s.kind == StitchKind::Normal)
                        .count()
                })
                .sum::<usize>();
            #[allow(clippy::cast_precision_loss)] // far below 2^52 stitches
            let seconds = stitches as f64 * 60.0 / f64::from(speed);
            json!({
                "id": op.id,
                "name": op.name,
                "kind": kind.map(OpKind::key),
                "number": index + 1,
                "thread": thread,
                "startsColour": starts_colour,
                "line2": format!("{} · {}", kind.map_or("Unknown", OpKind::label), items(count)),
                "time": (stitches > 0).then(|| about(seconds).trim_start_matches("About ").to_owned()),
                "line3": match (kind, read) {
                    // `ux-notes.md` 30.2: "Mixed · trim between words".
                    (Some(OpKind::Lettering), Some((s, _, _))) => {
                        format!("{} · {}", job.lettering_look[index], line3(OpKind::Lettering, s))
                    }
                    // Criterion 163 (`ux-notes.md` 27.2, E61): every item sews the font's own.
                    _ if job.own_stitches.get(index).copied().unwrap_or(false) => {
                        "Font's own stitches".to_owned()
                    }
                    (Some(k), Some((s, _, _))) if page.fabric.is_some() => {
                        line3_typed(k, s, &EmbroideryPage::overrides_of(k, op))
                    }
                    (Some(k), Some((s, _, _))) => line3(k, s),
                    _ => "Unknown kind".to_owned(),
                },
                // The kind's own fields by their stored keys (`spacing_mm` and `width_mm` differ
                // per kind).
                "numbers": kind.zip(read).map(|(k, (s, _, _))| {
                    k.fields()
                        .iter()
                        .map(|&f| (f.key().to_owned(), s.value(f)))
                        .collect::<serde_json::Map<_, _>>()
                }),
                // `ux-notes.md` 19.4: fewer lines placed than a Ripple's Lines (criterion 48).
                "placed": match (kind, read, plan_op.and_then(|p| job.plan.placed.get(p).copied().flatten())) {
                    (Some(OpKind::Ripple), Some((s, _, _)), Some(placed))
                        if placed < usize::from(s.lines()) => Some(format!("Placed: {placed} lines")),
                    _ => None,
                },
                "fabric": kind.map_or(Value::Null, |k| Session::row_fabric_view(page, k, op)),
                // `ux-notes.md` 27.1 (E60): Max width shows while the row holds outline text.
                "holdsOutlineText": job.outline_text.get(index).copied().unwrap_or(false),
                // Criteria 109 to 111, `ux-notes.md` 23.5: the Order block; Travel only on the
                // fills that travel (lead decision, Proposal: Contour and Meander have none
                // upstream).
                "sewing": kind.map(|k| {
                    let sewing = EmbroideryPage::sewing_of(op).0;
                    json!({
                        "order": match sewing.order {
                            Order::Nearest => "nearest",
                            Order::Drawing => "drawing",
                            Order::RightToLeft => "right_to_left",
                            Order::LeftToRight => "left_to_right",
                        },
                        "travel": matches!(k, OpKind::Tatami | OpKind::Guided | OpKind::Circular | OpKind::Gradient)
                            .then_some(sewing.travel),
                        "trimAfter": match sewing.trim_after {
                            TrimAfter::Automatic => "automatic",
                            TrimAfter::Always => "always",
                            TrimAfter::Never => "never",
                        },
                        "ties": sewing.ties,
                    })
                }),
                "output": op.output,
                "unfolds": kind.is_some(),
            })
        })
        .collect()
}

fn checks(page: &EmbroideryPage, job: &EmbroideryJob) -> Vec<Value> {
    let mut out = Vec::new();
    for (index, op) in page.operations.iter().enumerate() {
        let outside = &job.outside[index];
        if !outside.is_empty() {
            let verb = if outside.len() == 1 { "lies" } else { "lie" };
            out.push(json!({
                "severity": "block",
                "text": format!("{}: {} {verb} outside the work area.", op.name, items(outside.len())),
                "items": outside,
            }));
        }
    }
    if job.is_empty() {
        out.push(json!({"severity": "block", "text": "Nothing runs. Assign items to an operation.", "items": []}));
    }
    for (index, op) in page.operations.iter().enumerate() {
        let narrow = job.narrow[index];
        if narrow > 0 {
            let verb = if narrow == 1 { "is" } else { "are" };
            out.push(json!({
                "severity": "warn",
                "text": format!("{}: {} {verb} too narrow and runs as running stitch.", op.name, items(narrow)),
                "items": [],
            }));
        }
        let empty = job.no_area[index];
        if empty > 0 {
            let verb = if empty == 1 { "has" } else { "have" };
            out.push(json!({
                "severity": "warn",
                "text": format!("{}: {} {verb} no closed area.", op.name, items(empty)),
                "items": [],
            }));
        }
        // Criterion 56: the count selects the items; Export is not blocked.
        let no_rails = &job.no_rails[index];
        if !no_rails.is_empty() {
            let (verb, pronoun) = if no_rails.len() == 1 {
                ("has", "it is")
            } else {
                ("have", "they are")
            };
            out.push(json!({
                "severity": "warn",
                "text": format!(
                    "{}: {} {verb} no two rails; {pronoun} left out.",
                    op.name,
                    items(no_rails.len())
                ),
                "items": no_rails,
            }));
        }
        // Criterion 159 (`ux-notes.md` 27.1): a state, not a tip; the name unfolds the row.
        let (too_wide, max) = &job.too_wide[index];
        if !too_wide.is_empty() {
            let mm = format!("{max}");
            out.push(json!({
                "severity": "warn",
                "text": format!("{}: letters wider than {mm} mm are sewn at {mm} mm.", op.name),
                "items": too_wide,
            }));
        }
        // Criterion 163 (`ux-notes.md` 27.2): never a block; "Text" selects those texts.
        let (off_size, (min, max)) = &job.off_size[index];
        if !off_size.is_empty() {
            out.push(json!({
                "severity": "warn",
                "text": format!("Text outside the font's sizes ({min} to {max} %)."),
                "items": off_size,
            }));
        }
        // Criterion 82 (`ux-notes.md` 21.9): a Guided operation's guide checks.
        let (several, none) = &job.guide_checks[index];
        if !several.is_empty() {
            let verb = if several.len() == 1 { "has" } else { "have" };
            out.push(json!({
                "severity": "warn",
                "text": format!(
                    "{}: {} {verb} several guide lines; the first is used.",
                    op.name,
                    items(several.len())
                ),
                "items": several,
            }));
        }
        if !none.is_empty() {
            let verb = if none.len() == 1 { "has" } else { "have" };
            out.push(json!({
                "severity": "warn",
                "text": format!(
                    "{}: {} {verb} no guide line; sewn as tatami.",
                    op.name,
                    items(none.len())
                ),
                "items": none,
            }));
        }
    }
    out.extend(super::lettering_job::lettering_checks(page, job));
    out
}

/// The kinds the Add menu offers, each with what it would do.
fn kinds_json(page: &EmbroideryPage) -> Vec<Value> {
    OpKind::ALL
        .iter()
        .map(|&kind| {
            let last = page
                .operations
                .iter()
                .rev()
                .find(|op| EmbroideryPage::kind_of(op) == Some(kind));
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

#[cfg(test)]
mod tests {
    use curvyo_embroidery_core::EmbroiderySettings;

    use super::*;

    #[test]
    fn numbers_read_as_the_ux_notes_write_them() {
        assert_eq!(grouped(8_960), "8,960");
        assert_eq!(grouped(1_204_000), "1,204,000");
        assert_eq!(grouped(12), "12");
        assert_eq!(about(896.0), "About 14 min 56 s");
        let s = EmbroiderySettings::default();
        assert_eq!(line3(OpKind::Running, s), "2.5 mm, 1 ×");
        assert_eq!(line3(OpKind::Tatami, s), "0°, 0.25 mm, 3 mm");
        assert_eq!(line3(OpKind::Satin, s), "0.4 mm");
        assert_eq!(line3(OpKind::Bean, s), "2.5 mm, 1 ×", "UX 18.4");
        assert_eq!(line3(OpKind::Manual, s), "");
        assert_eq!(line3(OpKind::Zigzag, s), "2 mm, 2 mm");
        assert_eq!(line3(OpKind::EStitch, s), "2.5 mm, 2 mm, Inside", "UX 19.4");
        assert_eq!(line3(OpKind::Ripple, s), "5 lines, 2 mm, Inward, 2.5 mm");
    }
}
