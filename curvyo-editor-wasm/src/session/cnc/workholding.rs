//! Workholding on a CNC page (`specs/3q0n` slice 15, ADR eaet): each fixture's keep-out in work
//! coordinates, the toolpath check against it, Raise over fixtures and the lines the Output
//! checks, the Play bar and Start carry. The check is `curvyo_cnc_core::crossings`, the function
//! of the ATC route too; nothing here moves a cut.

use curvyo_cnc_core::{
    Clearance, CncJob, CrossKind, Crossing, KeepOut, Level, MAX_HEIGHT_MM, RaiseOver, Tolerance,
    Top, default_height, raise_over_fixtures, toolpath_legs,
};
use curvyo_document_core::{
    CNC_FIXTURE_HEIGHT_KEY, CNC_RAISE_OVER_FIXTURES_KEY, FixtureParams, NodeId,
};
use curvyo_laser_core::FixtureKind;
use serde_json::{Value, json};

use super::CncPage;
use crate::session::Session;

/// A fixture's height above the stock's top as the row and the check read it (S15-C1, S15-C2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::session) enum Height {
    /// The maker's own value: known to the check.
    Typed(f64),
    /// The default of the kind: shown as one, and unknown to the check until it is typed.
    Default(f64),
    /// No height (a holder, a fixture of an unknown kind): unknown to the check.
    Unset,
}

impl Height {
    /// The check's top: only a typed height is known.
    pub(in crate::session) fn top(self) -> Top {
        match self {
            Self::Typed(mm) => Level::new(mm).map_or(Top::Unknown, Top::Known),
            Self::Default(_) | Self::Unset => Top::Unknown,
        }
    }
}

/// The height of a fixture of the stored kind `kind` with `params`: a typed value in range, else
/// the default of its kind, else none.
pub(in crate::session) fn height_of(kind: &str, params: &FixtureParams) -> Height {
    let typed = params
        .get(CNC_FIXTURE_HEIGHT_KEY)
        .filter(|v| v.get("origin").and_then(Value::as_str) == Some("typed"))
        .and_then(|v| v.get("mm")?.as_f64())
        .filter(|mm| (0.0..=MAX_HEIGHT_MM).contains(mm));
    match (typed, default_height(kind)) {
        (Some(mm), _) => Height::Typed(mm),
        (None, Some(mm)) => Height::Default(mm),
        (None, None) => Height::Unset,
    }
}

/// The value the fixture row stores for a typed height: one decimal.
pub(in crate::session) fn typed_value(mm: f64) -> Value {
    json!({ "mm": (mm * 10.0).round() / 10.0, "origin": "typed" })
}

/// What the check reads of a page: its keep-outs and how the job is to be written over them.
pub(in crate::session) struct Workholding {
    /// The fixtures' keep-outs in work coordinates.
    pub keep: Vec<KeepOut>,
    /// The widest tool of the job's radius plus 2 mm, and 5 mm above a top.
    pub clearance: Clearance,
    /// Whether Raise over fixtures is on.
    pub raise: bool,
    /// Whether the page's dialect writes a Drill as a canned cycle (its rapids are not lifted).
    pub canned: bool,
    /// The top of the Z travel in work Z; `None` without a work offset.
    pub z_top: Option<Level>,
    /// Whether the controller's work offset is known (S15-C10).
    pub checked: bool,
}

impl Workholding {
    /// The job as it is written: its rapids lifted over the keep-outs when Raise is on.
    pub(in crate::session) fn written(&self, job: &CncJob, retract: f64) -> CncJob {
        let Some(retract) = Level::new(retract).filter(|_| self.raise) else {
            return job.clone();
        };
        raise_over_fixtures(
            job,
            &RaiseOver {
                keep_out: &self.keep,
                clearance: self.clearance,
                retract,
                leave_drills: self.canned,
                z_top: self.z_top,
            },
        )
    }

    /// The legs of the written job that still enter a keep-out, with the written job.
    pub(in crate::session) fn crossings(
        &self,
        job: &CncJob,
        retract: f64,
    ) -> (CncJob, Vec<Crossing>) {
        let written = self.written(job, retract);
        let found = curvyo_cnc_core::crossings(
            &toolpath_legs(&written),
            &self.keep,
            self.clearance,
            Tolerance::DEFAULT,
        );
        (written, found)
    }
}

/// The fixtures that are crossed, in the order of their first crossing, with how many moves.
fn named(found: &[Crossing]) -> (Vec<String>, usize) {
    let mut names: Vec<String> = Vec::new();
    let mut legs: Vec<usize> = Vec::new();
    for c in found {
        if !names.contains(&c.name) {
            names.push(c.name.clone());
        }
        if !legs.contains(&c.leg) {
            legs.push(c.leg);
        }
    }
    (names, legs.len())
}

/// "3 moves enter a keep-out" (UX 17.2).
fn moves_text(count: usize) -> String {
    if count == 1 {
        "1 move enters a keep-out".to_owned()
    } else {
        format!("{count} moves enter a keep-out")
    }
}

impl Session {
    /// The keep-outs of the active CNC page in work coordinates (X right, Y up from the page's
    /// front-left corner): each fixture on the bed with its rotated footprint and its top. A
    /// grid is a marking on the bed, not a thing that stands on it: it has none.
    pub(in crate::session) fn cnc_keep_outs(&self, page: &CncPage) -> Vec<KeepOut> {
        let height = page.page.size.height.as_mm();
        self.active_fixture_boxes()
            .into_iter()
            .filter(|f| !matches!(f.kind, FixtureKind::EngravedGrid | FixtureKind::Unknown))
            .map(|f| {
                let top = self
                    .document
                    .fixture(f.id)
                    .map_or(Top::Unknown, |s| height_of(&s.kind, &s.params).top());
                KeepOut {
                    id: f.id.full_id(),
                    name: f.name,
                    footprint: f.corners.map(|p| [p.x, height - p.y]).to_vec(),
                    top,
                }
            })
            .collect()
    }

    /// The value of the page's Raise over fixtures switch: what the maker stored, else on for a
    /// page with a fixture (Proposal, S15-C7).
    pub(in crate::session) fn cnc_raise_on(&self, page: NodeId, has_fixtures: bool) -> bool {
        self.document
            .manufacturing(page)
            .and_then(|m| m.process_values.get(CNC_RAISE_OVER_FIXTURES_KEY).cloned())
            .and_then(|v| v.as_bool())
            .unwrap_or(has_fixtures)
    }

    /// The page's keep-outs and settings for `job`; `None` on a page without a fixture that
    /// stands on the bed (the output is then today's, S15-C9).
    pub(in crate::session) fn cnc_workholding(
        &self,
        page: &CncPage,
        job: &CncJob,
    ) -> Option<Workholding> {
        let keep = self.cnc_keep_outs(page);
        if keep.is_empty() {
            return None;
        }
        let radius = job
            .runs
            .iter()
            .map(|r| r.tool.diameter.get() / 2.0)
            .fold(0.0, f64::max);
        let offset = self.manufacturing.cnc.work_offset;
        let z_top = offset
            .and_then(|(_, z)| z)
            .and_then(|z| Level::new(self.cnc_travel(page).max[2] - z));
        Some(Workholding {
            raise: self.cnc_raise_on(page.id, true),
            canned: page.copy.values.output_format.writes_canned_drills(),
            keep,
            clearance: Clearance::for_tool(radius),
            z_top,
            checked: offset.is_some(),
        })
    }

    /// Whether Raise over fixtures shows on the active CNC page and its value: `None` while the
    /// page has no fixture (S15-C7).
    #[must_use]
    pub fn cnc_raise_over_fixtures(&self) -> Option<bool> {
        let page = self.active_cnc()?;
        let on = self.cnc_raise_on(page.id, true);
        (!self.cnc_keep_outs(&page).is_empty()).then_some(on)
    }

    /// Sets Raise over fixtures of the active CNC page: one step "Raise over fixtures". Whether
    /// it changed.
    pub fn set_cnc_raise_over_fixtures(&mut self, on: bool) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        if self.cnc_keep_outs(&page).is_empty() || self.cnc_raise_on(page.id, true) == on {
            return false;
        }
        self.cnc_register_step(
            "Raise over fixtures",
            "raise_over_fixtures",
            Some(&Value::Bool(on)),
            "raise_over_fixtures",
            page.id,
        )
    }

    /// The controller's work offset (X and Y, and Z when it has one) the editor places fixtures
    /// with, `None` when it is not known (S15-C10). Session state, never the project.
    pub fn set_cnc_work_offset(&mut self, offset: Option<Vec<f64>>) {
        self.manufacturing.cnc.work_offset = offset.and_then(|o| match o[..] {
            [x, y] if x.is_finite() && y.is_finite() => Some(([x, y], None)),
            [x, y, z] if x.is_finite() && y.is_finite() && z.is_finite() => Some(([x, y], Some(z))),
            _ => None,
        });
    }

    /// The Output checks of the workholding (UX 17.2): "Fixtures not checked" without a work
    /// offset, else the moves that enter a keep-out by fixture. Nothing without a fixture.
    pub(in crate::session) fn cnc_workholding_checks(
        &self,
        page: &CncPage,
        job: &CncJob,
    ) -> Vec<Value> {
        let Some(wh) = self.cnc_workholding(page, job) else {
            return Vec::new();
        };
        let warn = |text: String| json!({"severity": "warn", "text": text, "items": [], "operation": null});
        if !wh.checked {
            return vec![warn(
                "Fixtures not checked: no work offset known.".to_owned(),
            )];
        }
        let (_, found) = wh.crossings(job, page.copy.values.safe_height.as_mm());
        if found.is_empty() {
            return Vec::new();
        }
        let (names, moves) = named(&found);
        vec![warn(format!(
            "{}: {}.",
            moves_text(moves),
            names.join(", ")
        ))]
    }

    /// What the panel reads of the workholding: the Raise switch, the Play bar's tail and the
    /// You rows of Start (S15-C5, S15-C6, S15-C10).
    pub(in crate::session) fn cnc_workholding_view(&self, page: &CncPage, job: &CncJob) -> Value {
        let Some(wh) = self.cnc_workholding(page, job) else {
            return Value::Null;
        };
        let (names, moves, cuts) = if wh.checked {
            let (_, found) = wh.crossings(job, page.copy.values.safe_height.as_mm());
            let (names, moves) = named(&found);
            let cut_names = named(
                &found
                    .iter()
                    .filter(|c| c.kind == CrossKind::Cut)
                    .cloned()
                    .collect::<Vec<_>>(),
            )
            .0;
            (names, moves, cut_names)
        } else {
            (Vec::new(), 0, Vec::new())
        };
        let line = if !wh.checked {
            Some("Fixtures not checked".to_owned())
        } else if moves > 0 {
            Some(moves_text(moves))
        } else {
            None
        };
        let mut rows: Vec<String> = cuts
            .iter()
            .map(|n| format!("The toolpath enters {n}"))
            .collect();
        if !wh.checked {
            rows.push("Fixtures not checked".to_owned());
        }
        json!({
            "raise": wh.raise,
            "checked": wh.checked,
            "enters": names,
            "line": line,
            "rows": rows,
        })
    }
}
