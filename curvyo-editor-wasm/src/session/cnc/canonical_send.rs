//! A CNC job as canonical text for a machine whose connector holds the spindle section
//! (`specs/bkdk-canonical-machine-interface` S1b-C20): the text, its tool table and the map keyed to
//! its blocks. A job the config cannot say as the profile does stays dialect text.

use curvyo_cnc_core::{
    CncJob, DEFAULT_CHANGE_HEIGHT_MM, DEFAULT_SPIN_UP_S, GcodeHeader, Measure, Rpm,
    canonical_job_mapped, canonical_pass_starts,
};
use curvyo_connector_core::JobTool;
use machine_formats_core::gcode::canonical;

use super::CncPage;
use super::export::CncCanonical;
use super::job::CncJobView;
use super::job_map::job_map_of;
use crate::session::Session;
use crate::session::machines::Mode;

impl Session {
    /// The job as canonical text, which the connector translates with its config (S1b-C20), for a
    /// page whose machine's connector holds the spindle section; `None` for any other.
    pub(super) fn canonical_for_send(
        &self,
        page: &CncPage,
        view: &CncJobView,
        moves: &CncJob,
        header: &GcodeHeader<'_>,
        rpm: Rpm,
        raised: bool,
    ) -> Option<CncCanonical> {
        let id = page.copy.id.as_deref()?;
        if !self.config_sends_canonical(id, Mode::Spindle) {
            return None;
        }
        canonical_of(page, view, moves, header, rpm, raised)
    }
}

/// The canonical text of `moves` with the spindle at `rpm`, `None` for a job that carries what the
/// config and the text cannot: a change raised over a fixture (job data), or, with a tool change,
/// a change height or spin-up that is not the default (they are not in the config, ADR x7wr
/// decision 1), or a plate on the workpiece at the stock's centre. Such a job is sent as the dialect text of the copy, as before **(Proposal)**.
pub(super) fn canonical_of(
    page: &CncPage,
    view: &CncJobView,
    moves: &CncJob,
    header: &GcodeHeader<'_>,
    rpm: Rpm,
    raised: bool,
) -> Option<CncCanonical> {
    let change = header.change;
    let default_change =
        (change.change_height.as_mm() - DEFAULT_CHANGE_HEIGHT_MM.max(header.safe.as_mm())).abs()
            < 1e-9
            && (change.spin_up.get() - DEFAULT_SPIN_UP_S).abs() < 1e-9;
    // A plate on the workpiece with the stock's centre as touch point: the centre is job data the
    // config does not hold (scenario D), so a job with a change goes as the copy's text.
    let stock_centre = matches!(header_setup(page), Some(Measure::OnStock { at: None, .. }));
    if raised || (moves.runs.len() > 1 && (!default_change || stock_centre)) {
        return None;
    }
    let (built, starts) = canonical_job_mapped(moves, header, rpm);
    let written = canonical::write(&built.program);
    let blocks: Vec<usize> = starts
        .iter()
        .map(|&k| written.lines.get(k).map(|&line| line as usize))
        .collect::<Option<_>>()?;
    let passes = canonical_pass_starts(moves, &blocks);
    let map = job_map_of(page, view, moves, &passes, &blocks);
    let tools = built
        .tools
        .iter()
        .map(|(number, tool)| {
            Some(JobTool {
                number: u32::try_from(*number).ok()?,
                name: Some(tool.name.clone()),
                description: Some(tool.description.clone()),
                rpm: Some(tool.rpm.get()),
            })
        })
        .collect::<Option<_>>()?;
    Some(CncCanonical {
        text: written.text,
        tools,
        map,
    })
}

/// The measure of the page's tool-change description, if it has one.
fn header_setup(page: &CncPage) -> Option<&Measure> {
    page.copy.values.change_setup.as_ref().map(|s| &s.measure)
}
