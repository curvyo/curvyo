//! The plotter play bar's tool line and stops (`specs/0159-cutting-plotter` criteria 51, 69,
//! `ux-notes.md` 20.3, 22.3): on a Design Space or two-carriage GPGL page the tools loaded at the
//! start, the tool change where Play stands, and the axis points where Play stops.

use super::super::Session;
use super::PlotterPage;
use super::job::{JobBuild, PlotterJob};

/// Positions closer than this on the axis are one place.
const SAME_PLACE: f64 = 1e-9;

/// The tool slots' plan of `page`'s job: the Maker 3's clamps on Design Space, the carriages on a
/// two-carriage GPGL page, `None` on a machine with one tool (HPGL, one-carriage GPGL, DXF).
pub(in crate::session) fn tool_plan(
    page: &PlotterPage,
    built: &PlotterJob,
) -> Option<curvyo_cutter_core::ToolPlan> {
    let values = &page.copy.values;
    if values.output_format.is_design_space() {
        Some(built.job.tool_plan())
    } else if values.output_format == curvyo_cutter_core::OutputFormat::CutcutGo {
        // `specs/0159` criterion 85: Draw and Score in clamp A, Cut and Perforate in clamp B.
        Some(built.job.cutcutgo_plan())
    } else if values.two_carriages() {
        Some(built.job.carriage_plan(values.cut_carriage))
    } else {
        None
    }
}

/// The play bar's second line of `page` with the head at `play` (`None`: the whole job): "Load:
/// ..." at the start or before Play, "Tool change: ..." at a change, else empty; `None` on a page
/// whose machine has one tool (HPGL, one-carriage GPGL).
pub(in crate::session) fn tool_line(
    page: &PlotterPage,
    built: &PlotterJob,
    play: Option<f64>,
) -> Option<String> {
    let tools = tool_plan(page, built)?;
    let axis = super::view_json::axis(page);
    let Some(at) = play.filter(|at| *at > SAME_PLACE) else {
        return Some(tools.load_text().unwrap_or_default());
    };
    let change = tools
        .changes
        .iter()
        .find(|c| (built.job.op_start(axis, c.op) - at).abs() <= SAME_PLACE);
    Some(
        change
            .map(curvyo_cutter_core::ToolChange::text)
            .unwrap_or_default(),
    )
}

impl Session {
    /// The fractions of the active plotter page's axis where Play stops: one per tool change
    /// (criterion 51); empty on another page or without clamps.
    pub(in crate::session) fn plotter_play_stops(&self) -> Vec<f64> {
        let Some(page) = self.active_plotter() else {
            return Vec::new();
        };
        let built = self.plotter_job(&page, JobBuild::Cached);
        let Some(plan) = tool_plan(&page, &built) else {
            return Vec::new();
        };
        let axis = super::view_json::axis(&page);
        let total = built.job.axis_total(axis);
        if total <= 0.0 {
            return Vec::new();
        }
        plan.changes
            .iter()
            .map(|c| built.job.op_start(axis, c.op) / total)
            .collect()
    }
}
