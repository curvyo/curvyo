//! The text of a restart's file: the entry's lines, then the job from its line (ADR 3vpj decision
//! 9). `LinuxCNC` opens it as a file of its host and the Duet gets it by `rr_upload`; both map the
//! lines of the run they see back to the job's by the number of entry lines.

/// The entry lines, then the job's lines from `from` on (1-based), each line ended; and how many
/// entry lines come first.
#[must_use]
pub(crate) fn entry_text(job: &str, from: u32, entry: &[String]) -> (String, u32) {
    let mut text = String::new();
    for line in entry {
        text.push_str(line);
        text.push('\n');
    }
    let skip = usize::try_from(from.saturating_sub(1)).unwrap_or(usize::MAX);
    for line in job.lines().skip(skip) {
        text.push_str(line);
        text.push('\n');
    }
    (text, u32::try_from(entry.len()).unwrap_or(u32::MAX))
}
