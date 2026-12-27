//! A CNC job as canonical text for a machine whose connector holds the spindle section
//! (`specs/bkdk-canonical-machine-interface` S1b-C20, S1b-C32 to S1b-C36): the text, its tool table
//! and the map keyed to its blocks. Every job of a moved machine goes this way; what the config
//! does not hold (a raised change, the stock's centre) is job data in the text (E6, E7).

use curvyo_cnc_core::{
    CncJob, GcodeHeader, JobData, OutputPair, Rpm, canonical_job_mapped_outputs,
    canonical_pass_starts,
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
    /// The job's text with its operations' outputs written as the connector translates the
    /// canonical job (S2b-C3), the refusal that names the operation (S2b-C4 to S2b-C6), and the
    /// canonical job when `with_map`.
    pub(super) fn cnc_with_outputs(
        &self,
        (page, view, moves): (&CncPage, &CncJobView, &CncJob),
        (header, rpm, data): (&GcodeHeader<'_>, Rpm, Option<&JobData>),
        uses: &[crate::session::output::operation_outputs::OutputUse],
        (mut text, with_map): (String, bool),
    ) -> (String, Option<String>, Option<CncCanonical>) {
        let id = page.copy.id.as_deref().unwrap_or_default();
        let mut refusal = None;
        let mut with_outputs = None;
        if let Some(data) = data.filter(|_| !uses.is_empty()) {
            match self.cnc_output_pairs(id, view.list_index.len(), uses) {
                Ok(pairs) => {
                    with_outputs =
                        Some(canonical_of(page, view, moves, header, (rpm, data), &pairs));
                }
                Err(why) => refusal = Some(why),
            }
        }
        if let Some(canonical) = &with_outputs {
            match self.cnc_translated(id, &canonical.text, uses, &canonical.tools, with_map) {
                Ok(translated) => text = translated,
                Err(why) => refusal = Some(why),
            }
        }
        let canonical = match with_outputs {
            Some(canonical) => with_map.then_some(canonical),
            None => data
                .filter(|_| with_map)
                .and_then(|data| self.canonical_for_send(page, view, moves, header, (rpm, data))),
        };
        (text, refusal, canonical)
    }

    /// The job as canonical text, which the connector translates with its config (S1b-C20), for a
    /// page whose machine's connector holds the spindle section; `None` for any other, which is
    /// sent dialect text from its copy as before.
    pub(super) fn canonical_for_send(
        &self,
        page: &CncPage,
        view: &CncJobView,
        moves: &CncJob,
        header: &GcodeHeader<'_>,
        (rpm, data): (Rpm, &JobData),
    ) -> Option<CncCanonical> {
        let id = page.copy.id.as_deref()?;
        self.config_sends_canonical(id, Mode::Spindle)
            .then(|| canonical_of(page, view, moves, header, (rpm, data), &[]))
    }
}

/// The canonical text of `moves` with the spindle at `rpm`, `data` the raised changes and the
/// stock's centre of the page (E6, E7).
pub(super) fn canonical_of(
    page: &CncPage,
    view: &CncJobView,
    moves: &CncJob,
    header: &GcodeHeader<'_>,
    (rpm, data): (Rpm, &JobData),
    pairs: &[Option<OutputPair>],
) -> CncCanonical {
    let (built, starts) = canonical_job_mapped_outputs(moves, header, rpm, data, pairs);
    let written = canonical::write(&built.program);
    // invariant: `starts` are indexes of the program's body, and `written.lines` has a line for each
    let blocks: Vec<usize> = starts.iter().map(|&k| written.lines[k] as usize).collect();
    let passes = canonical_pass_starts(moves, &blocks);
    let map = job_map_of(page, view, moves, &passes, &blocks);
    let tools = built
        .tools
        .iter()
        .map(|(number, tool)| JobTool {
            // invariant: a tool number of a job is 1 to 9999
            number: u32::try_from(*number).unwrap_or_else(|_| unreachable!()),
            name: Some(tool.name.clone()),
            description: Some(tool.description.clone()),
            rpm: Some(tool.rpm.get()),
        })
        .collect();
    CncCanonical {
        version: built.program.version(),
        text: written.text,
        tools,
        map,
    }
}
