//! The block table of a canonical job, naming the block each line of the translated job came from
//! (ADR 3vpj decision 4, `jobs/<id>.blocks.json`).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::job_map::JobMap;

/// The format of `jobs/<id>.blocks.json`.
pub const BLOCKS_FORMAT: u32 = 1;

/// What the connector keeps beside the translated text of a canonical job. The job is never
/// translated again: not on a restore, not after a config change, not after a crate bump.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blocks {
    /// The format of this file.
    pub format: u32,
    /// SHA-256 of the canonical text the client sent, lower-case hex.
    pub canonical_sha256: String,
    /// The version of the formats crate that translated it.
    pub formats_version: String,
    /// The machine config it was translated with (`null` in slice 1, when the connector holds none).
    pub base: Option<String>,
    /// Per line of the translated text, the canonical line of the block it came from, or 0 for a
    /// line the translator added.
    pub line_map: Vec<u32>,
    /// The canonical lines of the tool-change blocks (`T<n> M6`), ascending.
    pub changes: Vec<u32>,
}

impl Blocks {
    /// The block of output line `line` (1-based); `None` for a line the translator added.
    #[must_use]
    pub fn block_of(&self, line: u32) -> Option<u32> {
        let at = usize::try_from(line.checked_sub(1)?).ok()?;
        self.line_map.get(at).copied().filter(|&b| b != 0)
    }

    /// The first and the last output line of every tool-change block, in text order. A block's
    /// lines are one run: the lines of a change, its pause included, name the `T<n> M6` block.
    #[must_use]
    pub fn change_spans(&self) -> Vec<(u32, u32)> {
        let mut spans: Vec<(u32, u32)> = Vec::new();
        let mut open: Option<(u32, u32)> = None;
        for (at, &block) in self.line_map.iter().enumerate() {
            let line = u32::try_from(at + 1).unwrap_or(u32::MAX);
            let is_change = block != 0 && self.changes.binary_search(&block).is_ok();
            match (&mut open, is_change) {
                (Some((_, last)), true) if self.line_map[at - 1] == block => *last = line,
                (_, true) => {
                    spans.extend(open.take());
                    open = Some((line, line));
                }
                (_, false) => spans.extend(open.take()),
            }
        }
        spans.extend(open);
        spans
    }

    /// The map of a canonical job, named in canonical lines, as lines of the translated text: a
    /// pass starts at the first output line of its block, the marks run from the first output line
    /// of the first mark's block to the last output line of the last one's. `None` when a line
    /// starts no block that wrote a line.
    #[must_use]
    pub fn to_output(&self, map: &JobMap) -> Option<JobMap> {
        let mut first: HashMap<u32, u32> = HashMap::new();
        let mut last: HashMap<u32, u32> = HashMap::new();
        for (at, &block) in self.line_map.iter().enumerate() {
            if block != 0 {
                let line = u32::try_from(at + 1).unwrap_or(u32::MAX);
                first.entry(block).or_insert(line);
                last.insert(block, line);
            }
        }
        let mut out = map.clone();
        for op in &mut out.operations {
            for pass in &mut op.passes {
                *pass = *first.get(pass)?;
            }
        }
        if let Some([from, to]) = map.marks {
            out.marks = Some([*first.get(&from)?, *last.get(&to)?]);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(line_map: &[u32], changes: &[u32]) -> Blocks {
        Blocks {
            format: BLOCKS_FORMAT,
            canonical_sha256: String::new(),
            formats_version: "0.1.0".to_owned(),
            base: None,
            line_map: line_map.to_vec(),
            changes: changes.to_vec(),
        }
    }

    #[test]
    fn a_change_is_one_run_of_lines_and_two_changes_are_two() {
        let b = blocks(&[0, 3, 4, 4, 4, 5, 8, 8, 9], &[4, 8]);
        assert_eq!(b.change_spans(), [(3, 5), (7, 8)]);
        assert_eq!(b.block_of(1), None);
        assert_eq!(b.block_of(4), Some(4));
        assert_eq!(b.block_of(99), None);
    }

    #[test]
    fn two_changes_in_a_row_are_not_one_span() {
        let b = blocks(&[4, 4, 8, 8], &[4, 8]);
        assert_eq!(b.change_spans(), [(1, 2), (3, 4)]);
    }

    #[test]
    fn a_pass_start_is_the_first_output_line_of_its_block() {
        use crate::job_map::MapOperation;
        let b = blocks(&[0, 3, 5, 5, 7], &[]);
        let map = JobMap {
            operations: vec![MapOperation {
                name: "Pocket".into(),
                tool: 1,
                passes: vec![3, 5, 7],
            }],
            references: None,
            marks: None,
        };
        assert_eq!(b.to_output(&map).unwrap().operations[0].passes, [2, 3, 5]);
        let mut bad = map;
        bad.operations[0].passes = vec![4];
        assert!(b.to_output(&bad).is_none(), "line 4 starts no block");
    }
}
