//! The active CNC page as JSON for the front end (`specs/0161-cnc-output` criteria 1 to 12, 18,
//! 19, `ux-notes.md` 3 to 8): machine, tools, operations, checks, total, play, Export and
//! Send.

use curvyo_cnc_core::{BUILTINS, number};
use serde_json::{Value, json};

use super::super::Session;
use super::view_checks::{checks, plunge_notes};
use super::view_rows::{kinds, rows};
use super::view_text::{items, play_readout, total_time};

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
        // `specs/3q0n` S7-C4, S7-C7: a description that is refused writes no job file; its words.
        let refusal = self.cnc_change_refusal();
        if let Some(text) = &refusal {
            checks.push(json!({"severity": "warn", "text": text, "items": [], "operation": null}));
        }
        // Criterion 110: the map's warnings, once it is built.
        checks.extend(self.cnc_material_checks(&page, &job));
        // `specs/3q0n` S15-C5, S15-C10: the moves that enter a fixture's keep-out.
        checks.extend(self.cnc_workholding_checks(&page, &job.job));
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
                // N59 (Frage 522 A): step-down levels read "levels"; "passes" are tool passes.
                "lengths": format!("Cut {:.2} m · rapid {:.2} m · {passes} {}", cut / 1000.0, rapid / 1000.0, if passes == 1 { "level" } else { "levels" }),
            },
            // `specs/x0k2-continue-job` criterion 39: the Reference marks row, absent where the
            // dialect carries none.
            "referenceMarks": Self::cnc_marks_view(&page, &job.marks),
            "machineLine": format!("{} · {}", v.name, format.label()),
            // Criterion 140 (UX 28.2): a plain line per Plunge Pocket under the machine line.
            "notes": notes,
            "exportAllowed": !job.blocked() && refusal.is_none(),
            "fileType": format.file_type(),
            "toolpath": self.toolpath_view_pressed(page.id),
            "play": play_readout(&job, self.manufacturing.cnc.play),
            "toolLine": super::tool_order::tool_line(&page, &job, self.manufacturing.cnc.play, || self.cnc_change_views()),
            // Criteria 106, 109: the Material toggle, its busy look and the removed volume.
            "material": {
                "on": material,
                "building": self.cnc_material_building(),
                "removed": if material { self.cnc_removed_text(&job) } else { None },
            },
            "toolOrder": super::tool_order::tool_order_view(&page, &job),
            // `specs/3q0n` slice 15: Raise over fixtures, the Play bar's tail and the Start rows.
            "workholding": self.cnc_workholding_view(&page, &job.job),
            // Criterion 92: absent on Mach3, Mach4 and LinuxCNC pages (`cnc_connector`).
            "send": self.cnc_connector().map(|(id, address)| {
                // `0161` criterion 101: greyed with the connector's mode as its cause.
                let cause = self.send_shape_cause(crate::session::output::SendShape::SPINDLE);
                json!({"profileId": id, "address": address, "enabled": !job.blocked() && refusal.is_none() && cause.is_none(), "cause": cause})
            }),
            // Criterion 20: damaged values read as their defaults, with a notice.
            "notice": match page.damaged + job.damaged {
                0 => None,
                // `specs/5mrn-cnc-stock-on-canvas` UX section 6: the stock's own words.
                1 if page.stock_facts.thickness_damaged => Some(super::stock::THICKNESS_NOTICE),
                _ => Some("Some stored values could not be read and show their defaults."),
            },
        }))
    }
}
