//! The comment header of a G-code file: what it says of the job, the tools and the dialect.

use super::program::{Header, ToolRun};
use super::rules::Rules;
use super::{setup_change, text};

/// The header lines: the title, one line per tool, the work zero, the dialect's note and, for a
/// job with a tool-change plan, the note that the change needs a homed machine.
pub(super) fn header_lines(
    h: &Header<'_>,
    runs: &[ToolRun],
    rules: &Rules,
    planned: bool,
    out: &mut String,
) {
    let mut lines = vec![h.title.to_owned()];
    if runs.len() > 1 {
        // One line per tool in run order (CN27).
        let mut named: Vec<usize> = Vec::new();
        for run in runs {
            if !named.contains(&run.number) {
                named.push(run.number);
                lines.push(format!("T{}: {}", run.number, run.tool.description));
            }
        }
    } else {
        lines.push(format!("Tool: {}", h.tool.description));
    }
    lines.push("Work zero: front left corner of the page, Z 0 on top of the material".to_owned());
    lines.extend(rules.note.map(str::to_owned));
    if planned {
        lines.push(setup_change::HOMED_NOTE.to_owned());
    }
    for line in lines {
        out.push_str(&text::comment(rules.comment, &line));
        out.push('\n');
    }
}
