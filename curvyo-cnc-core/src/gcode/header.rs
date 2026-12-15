//! The comment header of a G-code file: what it says of the job, the page, the tools.

use super::{
    Length, ProgramLines, Rules, Tool, ToolChange, ToolKind, ToolRun, number, setup_change, text,
};

/// What the header names.
#[derive(Debug, Clone, Copy)]
pub struct GcodeHeader<'a> {
    /// The page's name.
    pub page: &'a str,
    /// The job's tool when it runs one (a job of several names each run's).
    pub tool: &'a Tool,
    /// The safe height above the top of the material.
    pub safe: Length,
    /// The profile's tool change and probe values.
    pub change: &'a ToolChange,
    /// The profile's header and footer lines (ADR hg07); none writes today's file.
    pub program: &'a ProgramLines,
}

/// How the header describes `tool`.
pub(super) fn tool_text(tool: &Tool) -> String {
    match tool.kind {
        ToolKind::Flat | ToolKind::Ball => {
            format!("{}, {} flutes", tool.name(), tool.flutes.get())
        }
        ToolKind::Drill => tool.name(),
        // The degree sign is no plain ASCII: the header spells it out.
        ToolKind::VBit => format!(
            "V-bit {} deg, {} mm, tip {} mm",
            tool.angle.get(),
            tool.diameter.get(),
            number(tool.tip.get())
        ),
    }
}

pub(super) fn header_lines(
    h: &GcodeHeader<'_>,
    runs: &[ToolRun],
    rules: &Rules,
    planned: bool,
    out: &mut String,
) {
    let mut lines = vec![format!("Curvyo CNC job: {}", h.page)];
    if runs.len() > 1 {
        // One line per tool in run order (CN27).
        let mut named: Vec<usize> = Vec::new();
        for run in runs {
            if !named.contains(&run.number) {
                named.push(run.number);
                lines.push(format!("T{}: {}", run.number, tool_text(&run.tool)));
            }
        }
    } else {
        lines.push(format!("Tool: {}", tool_text(h.tool)));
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
