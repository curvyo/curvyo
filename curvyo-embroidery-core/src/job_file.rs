//! The job file of a stitch plan (`specs/0160-embroidery` criteria 14, 118, `adrs.md` EM35): one
//! writer per output format behind one exhaustive match.

use crate::dst_write::{DstError, write_dst};
use crate::exp_write::write_exp;
use crate::jef_write::write_jef;
use crate::operation::ThreadColour;
use crate::pes_write::write_pes;
use crate::plan::StitchPlan;
use crate::profile::OutputFormat;
use crate::u01_write::write_u01;
use crate::vp3_write::write_vp3;
use crate::xxx_write::write_xxx;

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

/// The `format` file of `plan` labelled `label` (the page name); `names` holds each plan
/// operation's name, which VP3 writes as its threads' names.
///
/// # Errors
/// [`DstError::StepTooLong`] from the DST writer, which the step split never lets happen.
pub fn write_job(
    format: OutputFormat,
    label: &str,
    plan: &StitchPlan,
    names: &[String],
) -> Result<Vec<u8>, DstError> {
    let stitches = &plan.stitches;
    Ok(match format {
        OutputFormat::Dst => write_dst(label, stitches)?,
        OutputFormat::Jef => write_jef(stitches, &block_threads(plan)),
        OutputFormat::Exp => write_exp(stitches),
        OutputFormat::Pes => write_pes(label, stitches, &block_threads(plan)),
        OutputFormat::Vp3 => write_vp3(stitches, &block_threads(plan), &block_names(plan, names)),
        OutputFormat::Xxx => write_xxx(stitches, &block_threads(plan)),
        OutputFormat::U01 => write_u01(stitches),
    })
}
