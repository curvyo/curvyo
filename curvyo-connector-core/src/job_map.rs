//! The job map the app sends beside a mill job's text: operations with name, tool and the line of
//! each pass start (`specs/x0k2-continue-job` adrs X1).

use serde::{Deserialize, Serialize};

/// One operation of the job, in the order of the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapOperation {
    /// The operation's name as the page shows it.
    pub name: String,
    /// The T number of the tool that cuts it.
    pub tool: u32,
    /// The line (1-based, as the job text counts) at which each pass starts, ascending.
    pub passes: Vec<u32>,
}

/// The operations of a job and where their passes start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMap {
    /// The operations in the order they run; each has at least one pass.
    pub operations: Vec<MapOperation>,
}

impl JobMap {
    /// Whether the map is fit for a job of `lines` lines: every operation has a pass, every
    /// pass line lies in the job and the lines ascend over the whole map; the connector answers
    /// `Malformed` otherwise.
    #[must_use]
    pub fn fits(&self, lines: usize) -> bool {
        let mut last = 0;
        self.operations.iter().all(|op| {
            !op.passes.is_empty()
                && op.passes.iter().all(|&line| {
                    let ok = line > last && usize::try_from(line).is_ok_and(|l| l <= lines);
                    last = line;
                    ok
                })
        })
    }

    /// The index of the operation that holds `line`: the last one whose first pass starts at or
    /// before it; `None` before the first pass.
    #[must_use]
    pub(crate) fn operation_at(&self, line: u32) -> Option<usize> {
        self.operations
            .iter()
            .rposition(|op| op.passes.first().is_some_and(|&first| first <= line))
    }

    /// The first index of the run of operations with the tool of operation `index`: the
    /// operations before it that follow one another with that tool, no change between.
    #[must_use]
    pub(crate) fn run_start(&self, index: usize) -> usize {
        let tool = self.operations[index].tool;
        (0..index)
            .rev()
            .take_while(|&i| self.operations[i].tool == tool)
            .last()
            .unwrap_or(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(tool: u32, passes: &[u32]) -> MapOperation {
        MapOperation {
            name: format!("Op {tool}"),
            tool,
            passes: passes.to_vec(),
        }
    }

    fn map() -> JobMap {
        JobMap {
            operations: vec![op(1, &[5, 9]), op(1, &[14]), op(2, &[20, 25]), op(1, &[30])],
        }
    }

    #[test]
    fn a_map_fits_a_job_it_lies_in_and_ascends() {
        assert!(map().fits(30));
        assert!(!map().fits(29), "a pass line past the end");
        let mut m = map();
        m.operations[1].passes = vec![9];
        assert!(!m.fits(30), "equal lines do not ascend");
        m.operations[1].passes = vec![];
        assert!(!m.fits(30), "an operation without a pass");
        let zero = JobMap {
            operations: vec![op(1, &[0])],
        };
        assert!(!zero.fits(30), "lines count from 1");
    }

    #[test]
    fn the_operation_of_a_line_is_the_last_that_started_before_it() {
        let m = map();
        assert_eq!(m.operation_at(4), None);
        assert_eq!(m.operation_at(5), Some(0));
        assert_eq!(m.operation_at(13), Some(0));
        assert_eq!(m.operation_at(14), Some(1));
        assert_eq!(m.operation_at(99), Some(3));
    }

    #[test]
    fn a_run_ends_at_a_change_and_never_reaches_over_another_tool() {
        let m = map();
        assert_eq!(m.run_start(0), 0);
        assert_eq!(m.run_start(1), 0);
        assert_eq!(m.run_start(2), 2);
        assert_eq!(m.run_start(3), 3, "tool 1 again after tool 2 is a new run");
    }
}
