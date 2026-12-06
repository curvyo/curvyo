//! The job file of a stitch plan (`specs/0160-embroidery` criteria 14, 118, `adrs.md` EM35): one
//! writer per output format behind one exhaustive match.

use crate::formats::dst::write::DstError;
use crate::formats::{FileFormat, OutputFormat, WriteInput};
use crate::operation::ThreadColour;
use crate::plan::StitchPlan;

/// The thread of each colour block of `plan`, in sewing order: a new one at each change of
/// thread, as the plan writes a colour change there.
#[must_use]
pub fn block_threads(plan: &StitchPlan) -> Vec<ThreadColour> {
    let mut threads: Vec<ThreadColour> = Vec::new();
    for block in &plan.blocks {
        if threads.last() != Some(&block.thread) {
            threads.push(block.thread);
        }
    }
    threads
}

/// The name of each colour block of `plan`, in sewing order: the name of its first block's
/// operation in `names` (one per plan operation; criterion 129, Proposal), empty past the list;
/// an operation that sews several colour blocks (a Tartan) names them `"<operation> <n>"` from 1
/// (criterion 151).
#[must_use]
pub fn block_names(plan: &StitchPlan, names: &[String]) -> Vec<String> {
    let mut starts: Vec<usize> = Vec::new();
    let mut thread = None;
    for block in &plan.blocks {
        if thread != Some(block.thread) {
            thread = Some(block.thread);
            starts.push(block.operation);
        }
    }
    let mut seen: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    starts
        .iter()
        .map(|&op| {
            let name = names.get(op).cloned().unwrap_or_default();
            let total = starts.iter().filter(|&&o| o == op).count();
            let n = seen.entry(op).or_insert(0);
            *n += 1;
            if total > 1 {
                format!("{name} {n}")
            } else {
                name
            }
        })
        .collect()
}

/// Why a job file cannot be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum JobError {
    /// The format's writer refused the stitch list.
    #[error(transparent)]
    Write(#[from] DstError),
    /// The format is read-only: its table row has no writer.
    #[error("the {0} format has no writer")]
    NoWriter(&'static str),
}

/// The `format` file of `plan` labelled `label` (the page name); `names` holds each plan
/// operation's name, which VP3 writes as its threads' names.
///
/// # Errors
/// [`JobError::Write`] with [`DstError::StepTooLong`] from the DST writer, which the step split
/// never lets happen; [`JobError::NoWriter`] for a read-only format, which no format has today.
pub fn write_job(
    format: OutputFormat,
    label: &str,
    plan: &StitchPlan,
    names: &[String],
) -> Result<Vec<u8>, JobError> {
    write_with(format.facts(), label, plan, names)
}

/// [`write_job`] by a table row.
fn write_with(
    facts: &FileFormat,
    label: &str,
    plan: &StitchPlan,
    names: &[String],
) -> Result<Vec<u8>, JobError> {
    let write = facts.write.ok_or(JobError::NoWriter(facts.key))?;
    Ok(write(&WriteInput {
        label,
        stitches: &plan.stitches,
        threads: &block_threads(plan),
        names: &block_names(plan, names),
    })?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::OutputFormat;

    #[test]
    fn a_row_without_a_writer_is_a_named_error_and_every_format_has_one() {
        let plan = StitchPlan::default();
        let mut read_only = *OutputFormat::Dst.facts();
        read_only.write = None;
        assert_eq!(
            write_with(&read_only, "x", &plan, &[]),
            Err(JobError::NoWriter("dst"))
        );
        for format in OutputFormat::ALL {
            assert!(!matches!(
                write_job(format, "x", &plan, &[]),
                Err(JobError::NoWriter(_))
            ));
        }
    }
}
