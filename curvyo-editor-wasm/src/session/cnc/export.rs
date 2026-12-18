//! Export job file and Send to machine of a CNC page (`specs/0161-cnc-output` criteria 12 to 14,
//! 19): the page's G-code under the laser export's name rule, refused while a check blocks; the
//! same bytes go to the connector of the page's user profile.

use curvyo_cnc_core::{GcodeHeader, OutputFormat, move_lines, write_gcode};

use crate::session::machines::UNTESTED_ON_HARDWARE;

use super::super::Session;
use super::super::output::{SendShape, SentJobFile};

/// A CNC job file for the save dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct CncExport {
    /// The file's bytes.
    pub bytes: Vec<u8>,
    /// The page's name, for the file name.
    pub page: String,
    /// The save dialog's file type ("GRBL G-code").
    pub file_type: String,
    /// The extension without its dot ("nc").
    pub extension: &'static str,
    /// The tool-change plan the connector's guide runs from, when the page's profile has a
    /// description and its dialect writes it (`specs/3q0n` slice 7).
    pub plan: Option<curvyo_connector_core::change_guide::ChangePlan>,
    /// Where each operation's passes start, for the connector's entry points; only read when the
    /// job is sent (`specs/x0k2-continue-job` adrs X1).
    pub map: Option<curvyo_connector_core::JobMap>,
}

impl Session {
    /// The job file of the active CNC page; `None` on another page or while a check blocks
    /// Export. Nothing is written to the project, so an export is no history step.
    #[must_use]
    pub fn cnc_export(&self) -> Option<CncExport> {
        self.cnc_written(false)
    }

    /// [`Self::cnc_export`], with the job map when `with_map` (it writes the lines of the moves).
    fn cnc_written(&self, with_map: bool) -> Option<CncExport> {
        let page = self.active_cnc()?;
        let job = self.cnc_job(&page, super::job::CncBuild::Export);
        // A description that fails its check writes no job file (S7-C4).
        let travel = self.cnc_travel(&page);
        if job.blocked()
            || super::tool_change::checked(&page, &travel).is_err()
            || super::changer::refusal(&page, &travel, &job.job).is_some()
        {
            return None;
        }
        // S15-C7: the rapids over the page's fixtures are lifted over them; a page without a
        // fixture, or none that a rapid crosses, writes what it always did (S15-C9).
        let lifted = self
            .cnc_workholding(&page, &job.job)
            .map(|wh| wh.written(&job.job, page.copy.values.safe_height.as_mm()));
        let job_moves = lifted.as_ref().unwrap_or(&job.job);
        let format: OutputFormat = page.copy.values.output_format;
        // The job's first tool: the first running operation's; a job of several tools names
        // each run's (criterion 72).
        let tool = job.list_index.first().map_or(&page.tools[0], |&list| {
            page.tool(&page.settings_of(&page.operations[list]).0.tool)
        });
        let rpm = job.job.runs.first().map_or(tool.rpm, |run| run.tool.rpm);
        let header = GcodeHeader {
            page: &page.page.name,
            tool,
            safe: page.copy.values.safe_height,
            change: &page.copy.values.change,
            program: &page.copy.values.program,
        };
        let raised = self
            .manufacturing
            .cnc
            .raised
            .get(&page.id)
            .cloned()
            .unwrap_or_default();
        let described =
            super::changer::written(&page, &travel, job_moves, &header, &raised, format, rpm)
                .or_else(|| {
                    super::tool_change::written(&page, &travel, job_moves, &header, format, rpm)
                });
        let (text, plan, written_lines) = match described {
            Some(w) => (w.text, Some(w.plan), Some(w.move_lines)),
            None => (write_gcode(job_moves, &header, format, rpm), None, None),
        };
        let map = with_map
            .then(|| {
                let lines =
                    written_lines.unwrap_or_else(|| move_lines(job_moves, &header, format, rpm));
                super::job_map::job_map(&page, &job, job_moves, &lines)
            })
            .flatten();
        Some(CncExport {
            bytes: text.into_bytes(),
            page: page.page.name.clone(),
            file_type: file_type_line(format),
            extension: format.extension(),
            plan,
            map,
        })
    }

    /// The profile id and connector address of the active CNC page's user profile, `None`
    /// without an address (a built-in has none) or on a dialect that is not sent (criterion 92).
    pub(in crate::session) fn cnc_connector(&self) -> Option<(String, String)> {
        let record = self.cnc_record()?;
        // Criterion 92: Mach3, Mach4 and LinuxCNC load files themselves.
        if !self.active_cnc()?.copy.values.output_format.can_send() {
            return None;
        }
        let address = record.values.connection.connector_address.trim().to_owned();
        (!address.is_empty()).then_some((record.id, address))
    }

    /// Send to machine on a CNC page (criterion 19): the bytes Export would write, for the
    /// connector of the page's profile; `None` without one or while a check blocks. Nothing is
    /// written to the project.
    pub fn cnc_send_job(&mut self) -> Option<SentJobFile> {
        let (profile_id, address) = self.cnc_connector()?;
        // `0161` criterion 101: a spindle job never goes to a connector in laser mode; nor
        // without a pairing, as on a laser page (`0125` S3).
        if self.family_link_cause().is_some() || self.send_shape_cause(SendShape::SPINDLE).is_some()
        {
            return None;
        }
        let export = self.cnc_written(true)?;
        let state = &mut self.manufacturing.cnc;
        state.sent = Some(String::from_utf8_lossy(&export.bytes).into_owned());
        let token = state.next_send;
        state.next_send = state.next_send.wrapping_add(1);
        Some(SentJobFile {
            bytes: export.bytes,
            name: export.page,
            profile_id,
            address,
            token,
            shape: SendShape::SPINDLE,
            step_um: None,
            plan: export.plan,
            map: export.map,
        })
    }
}

/// `n` with a comma every three digits ("1,234").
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

/// The Paused line of `job` held at its `M0` after `answered` lines (`specs/0161-cnc-output`
/// criterion 79, `adrs.md` CN30): GRBL answers the `M0` only after the resume, so it is line
/// `answered + 1` and its comment the line before: "Paused at line 412: Tool change: T2 Drill 3
/// mm"; `None` when that line is no `M0` after a comment.
#[must_use]
pub fn paused_line(job: &str, answered: usize) -> Option<String> {
    let lines: Vec<&str> = job.lines().collect();
    if lines.get(answered).map(|l| l.trim()) != Some("M0") {
        return None;
    }
    let comment = lines
        .get(answered.checked_sub(1)?)?
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?;
    Some(format!(
        "Paused at line {}: {}",
        grouped(answered + 1),
        comment.trim_end_matches('.')
    ))
}

impl Session {
    /// The Paused line of the CNC job this session sent last, held after `answered` lines
    /// (criterion 79); `None` without one, at a pause that is no tool change and off a CNC page
    /// (a plotter page shares the footer, `specs/0159` criterion 99).
    #[must_use]
    pub fn cnc_paused_line(&self, answered: usize) -> Option<String> {
        self.active_cnc()?;
        paused_line(self.manufacturing.cnc.sent.as_deref()?, answered)
    }
}

/// The save dialog's type line: the dialect's file type and, while no real test is on record,
/// ", untested on hardware" (`specs/t049-cnc-controllers` criterion 30, UX 4).
fn file_type_line(format: OutputFormat) -> String {
    let mut line = format.file_type().to_owned();
    if !format.hardware_tested() {
        line.push_str(", ");
        line.push_str(&UNTESTED_ON_HARDWARE.to_lowercase());
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c79_the_paused_line_names_the_m0_line_and_its_comment() {
        let job = "(Curvyo CNC job: A)\nG0 Z5\nM5\n(Tool change: T2 Drill 3 mm)\nM0\nM3 S12000\n";
        assert_eq!(
            paused_line(job, 4).as_deref(),
            Some("Paused at line 5: Tool change: T2 Drill 3 mm")
        );
        assert_eq!(paused_line(job, 3), None);
        let long = format!("{}(Remove the probe clip.)\nM0\n", "G0 X1\n".repeat(1_000));
        assert_eq!(
            paused_line(&long, 1_001).as_deref(),
            Some("Paused at line 1,002: Remove the probe clip")
        );
    }
}
