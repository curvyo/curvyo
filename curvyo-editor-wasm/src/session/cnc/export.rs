//! Export job file and Send to machine of a CNC page (`specs/0161-cnc-output` criteria 12 to 14,
//! 19): the page's G-code under the laser export's name rule, refused while a check blocks; the
//! same bytes go to the connector of the page's user profile.

use curvyo_cnc_core::{
    ChangeSource, GcodeHeader, MachineZ, OutputFormat, canonical_data, move_lines, write_gcode,
};

use crate::session::machines::{Mode, UNTESTED_ON_HARDWARE};

use super::super::Session;
use super::super::output::{SendShape, SentJobFile};
use super::tool_change::stock_top;
use crate::session::output::operation_outputs::cnc_output_uses;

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
    /// The job as canonical text for a moved machine (`specs/bkdk` S1b-C20); only built when the
    /// job is sent.
    pub canonical: Option<CncCanonical>,
    /// Why the outputs its operations switch cannot go out, with the operation named
    /// (`specs/bkdk` S2b-C4 to S2b-C6); the job is then neither exported nor sent.
    pub refusal: Option<String>,
}

/// A CNC job as the connector takes it when it holds the machine's config: the canonical text, the
/// tools it names and the map keyed to its blocks (`SubmitJobMap`, S1-C23).
#[derive(Debug, Clone, PartialEq)]
pub struct CncCanonical {
    /// The canonical version the text needs (2 when it holds E6 or E7).
    pub version: u32,
    /// The canonical text.
    pub text: String,
    /// The `SubmitJob.tools` table.
    pub tools: Vec<curvyo_connector_core::JobTool>,
    /// Where each operation's passes start, as block lines of `text`.
    pub map: Option<curvyo_connector_core::JobMap>,
}

impl Session {
    /// The job file of the active CNC page; `None` on another page or while a check blocks
    /// Export. Nothing is written to the project, so an export is no history step.
    #[must_use]
    pub fn cnc_export(&self) -> Option<CncExport> {
        self.cnc_written(false).filter(|e| e.refusal.is_none())
    }

    /// [`Self::cnc_export`], with the job map when `with_map` (it writes the lines of the moves).
    pub(super) fn cnc_written(&self, with_map: bool) -> Option<CncExport> {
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
        // E6 and E7: what the page says of its changes and the connector's config does not hold
        let uses = cnc_output_uses(&page, &job);
        let data = (with_map || !uses.is_empty()).then(|| {
            canonical_data(
                job_moves,
                ChangeSource {
                    changer: super::changer::of(&page),
                    setup: page.copy.values.change_setup.as_ref(),
                    stock: stock_top(&page).as_ref(),
                },
                format,
                (
                    &raised,
                    // invariant: the travel is validated finite
                    MachineZ::new(travel.max[2]).unwrap_or_else(|| unreachable!()),
                ),
            )
        });
        let (text, refusal, canonical) = self.cnc_with_outputs(
            (&page, &job, job_moves),
            (&header, rpm, data.as_ref()),
            &uses,
            (text, with_map),
        );
        // A table of a newer format asks for numbers this Curvyo cannot read (nht4 decision 4).
        let refusal = refusal.or_else(|| {
            page.copy
                .id
                .as_deref()
                .and_then(|id| self.tool_table_cause(id))
                .map(str::to_owned)
        });
        Some(CncExport {
            bytes: text.into_bytes(),
            page: page.page.name.clone(),
            file_type: file_type_line(format),
            extension: format.extension(),
            plan,
            map,
            canonical,
            refusal,
        })
    }

    /// Why the active CNC page's job cannot go to the page's connector: the mode, then the dialect
    /// keys of its controller (`specs/bkdk` S1-C29, UX 1.3).
    pub(in crate::session) fn cnc_send_cause(&self) -> Option<&'static str> {
        self.send_shape_cause(SendShape::SPINDLE).or_else(|| {
            let page = self.active_cnc()?;
            // A moved machine is sent what its connector holds, so the key its section names is
            // the one the controller must take (S1b-C23).
            let page_key = page.copy.values.output_format.dialect().key();
            let id = page.copy.id.as_deref();
            // One order in every family (ux-notes 2.1, after the causes of 1.3 above): while the
            // connector's answer is not taken the page's own key is the one that counts, so a
            // controller that does not take it is said before the wait; then waiting, the key,
            // the copy.
            if let Some(id) = id
                && let Some(cause) = self.config_wait_cause(id)
            {
                let pending = !self.config_linked(id);
                return Some(
                    pending
                        .then(|| self.send_key_cause(page_key))
                        .flatten()
                        .unwrap_or(cause),
                );
            }
            let copy_cause = || id.and_then(|id| self.cnc_config_copy_cause(id, &page.copy.values));
            if let Some(id) = id
                && self.config_sends_canonical(id, Mode::Spindle)
            {
                if let Some(cause) = self.canonical_key_cause(id, Mode::Spindle) {
                    return Some(cause);
                }
                if let Some(cause) = self.canonical_version_cause(|| {
                    self.cnc_written(true)
                        .and_then(|e| e.canonical)
                        .map_or(1, |c| c.version)
                }) {
                    return Some(cause);
                }
                return copy_cause();
            }
            self.send_key_cause(page_key).or_else(copy_cause)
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
        if self.family_link_cause().is_some() || self.cnc_send_cause().is_some() {
            return None;
        }
        let export = self.cnc_written(true)?;
        // S2b-C4 to S2b-C6: nothing is sent of a job whose outputs the machine cannot switch.
        if export.refusal.is_some() {
            return None;
        }
        let streamed = export.canonical.is_none()
            || self.active_cnc().is_some_and(|page| {
                page.copy
                    .id
                    .as_deref()
                    .is_some_and(|id| self.config_holds_cnc_copy(id, &page.copy.values))
            });
        let state = &mut self.manufacturing.cnc;
        // The guide's "Paused at line n" reads the lines the connector streams, which are the
        // dialect text of the copy for a canonical job too (S1b-C29).
        // A copy that differs from the connector's section is not what streams: the lines the
        // guide reads are then unknown (S1b-C22 B).
        state.sent = streamed.then(|| String::from_utf8_lossy(&export.bytes).into_owned());
        let token = state.next_send;
        state.next_send = state.next_send.wrapping_add(1);
        // A canonical job sends no change plan: the connector plans the change itself (S1-C23).
        let (bytes, shape, plan, map, tools) = match export.canonical {
            Some(c) => (
                c.text.into_bytes(),
                SendShape::SPINDLE.canonical(),
                None,
                c.map,
                c.tools,
            ),
            None => (
                export.bytes,
                SendShape::SPINDLE,
                export.plan,
                export.map,
                Vec::new(),
            ),
        };
        Some(SentJobFile {
            bytes,
            name: export.page,
            profile_id,
            address,
            token,
            shape,
            step_um: None,
            plan,
            map,
            tools,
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

/// The 1-based line of the `M6` a `LinuxCNC` wait stands at (`specs/bkdk` UX 1.4, ADR bkdk C24):
/// the controller reports the last motion line before it (`shown`, 1-based), so the first line
/// after it that holds `M6`, read over lines without motion only; `None` when a move comes first or
/// no `M6` follows.
#[must_use]
pub fn tool_wait_line(job: &str, shown: usize) -> Option<u32> {
    for (index, raw) in job.lines().enumerate().skip(shown) {
        let code = raw.split(';').next().unwrap_or("");
        let mut depth = 0u32;
        let bare: String = code
            .chars()
            .filter(|&c| match c {
                '(' => {
                    depth += 1;
                    false
                }
                ')' => {
                    depth = depth.saturating_sub(1);
                    false
                }
                _ => depth == 0,
            })
            .collect();
        let words: Vec<String> = bare
            .split_whitespace()
            .map(str::to_ascii_uppercase)
            .collect();
        if words.iter().any(|w| w == "M6") {
            return u32::try_from(index + 1).ok();
        }
        let moves = words.iter().any(|w| {
            w.starts_with(['X', 'Y', 'Z', 'I', 'J', 'K'])
                || matches!(w.as_str(), "G0" | "G1" | "G2" | "G3")
        });
        if moves {
            return None;
        }
    }
    None
}

impl Session {
    /// The line of the `M6` a `LinuxCNC` wait stands at, in the CNC job this session sent last,
    /// for the line `shown` (1-based); `None` without that text or `M6` (the shown line stays).
    #[must_use]
    pub fn cnc_wait_line(&self, shown: usize) -> Option<u32> {
        self.active_cnc()?;
        tool_wait_line(self.manufacturing.cnc.sent.as_deref()?, shown)
    }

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
    fn bkdk_s1_c31_the_wait_line_is_the_m6_line_after_the_reported_motion_line() {
        let job = "(job)\nG21\nG1 X5 Y5\n(Tool change: T2)\nM5\nT2 M6\nG43\nG0 Z5\nM6\n";
        // The controller says line 3 (the last move); the M6 is line 6.
        assert_eq!(tool_wait_line(job, 3), Some(6));
        // A move comes first: the reported line stays.
        assert_eq!(tool_wait_line(job, 6), None);
        assert_eq!(tool_wait_line("G0 X1\nG0 X2\n", 1), None);
        // A comment that says M6 is no M6.
        assert_eq!(tool_wait_line("G1 X1\n(M6 later)\nG1 X2\n", 1), None);
    }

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
