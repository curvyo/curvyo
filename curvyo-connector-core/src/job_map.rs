//! The job map the app sends beside a mill job's text: operations with name, tool and the line of
//! each pass start (`specs/x0k2-continue-job` adrs X1).

use serde::{Deserialize, Serialize};

use crate::message::JobMode;
use crate::millimetres::Millimetres;
use crate::turn::MIN_SPREAD;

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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobMap {
    /// The operations in the order they run; each has at least one pass. A laser job has none.
    pub operations: Vec<MapOperation>,
    /// The centres of the two reference marks the job burns or cuts first, work X and Y as the text
    /// writes them (`specs/x0k2-continue-job` adrs X14); absent in a job without marks and in a map
    /// of an older app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub references: Option<[[Millimetres; 2]; 2]>,
    /// The first and the last line of the marks, counted from 1; present exactly when
    /// `references` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks: Option<[u32; 2]>,
}

impl JobMap {
    /// Whether the map is fit for a job of `lines` lines run in `mode`; the connector answers
    /// `Malformed` otherwise (adrs X14, "slice 7").
    /// - `references` and `marks` come both or neither; the marks lie in the job (`1 <= first <=
    ///   last <= lines`) and the two points are finite and at least [`MIN_SPREAD`] apart.
    /// - A spindle map has operations (each has a pass, every pass line lies in the job, the lines
    ///   ascend over the whole map), and its marks end before the first pass.
    /// - A laser map has no operations and has marks.
    #[must_use]
    pub fn fits(&self, lines: usize, mode: Option<JobMode>) -> bool {
        let lines_ok = self.passes_fit(lines);
        let marks_ok = match (self.references, self.marks) {
            (None, None) => true,
            (Some(points), Some([first, last])) => {
                let [a, b] = points;
                let finite = points.iter().flatten().all(|v| v.0.is_finite());
                finite
                    && libm::hypot(a[0].0 - b[0].0, a[1].0 - b[1].0) >= MIN_SPREAD
                    && first >= 1
                    && first <= last
                    && usize::try_from(last).is_ok_and(|l| l <= lines)
                    && self
                        .operations
                        .first()
                        .and_then(|op| op.passes.first())
                        .is_none_or(|&pass| last < pass)
            }
            _ => false,
        };
        match mode {
            Some(JobMode::Spindle) => lines_ok && marks_ok && !self.operations.is_empty(),
            Some(JobMode::Laser) => self.operations.is_empty() && self.marks.is_some() && marks_ok,
            None => false,
        }
    }

    /// Whether every operation has a pass, every pass line lies in the job and the lines ascend.
    fn passes_fit(&self, lines: usize) -> bool {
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
            references: None,
            marks: None,
        }
    }

    const SPINDLE: Option<JobMode> = Some(JobMode::Spindle);
    const LASER: Option<JobMode> = Some(JobMode::Laser);

    fn laser() -> JobMap {
        JobMap {
            operations: Vec::new(),
            references: Some([
                [Millimetres(15.0), Millimetres(15.0)],
                [Millimetres(125.0), Millimetres(25.0)],
            ]),
            marks: Some([8, 15]),
        }
    }

    #[test]
    fn a_map_fits_a_job_it_lies_in_and_ascends() {
        assert!(map().fits(30, SPINDLE));
        assert!(!map().fits(29, SPINDLE), "a pass line past the end");
        let mut m = map();
        m.operations[1].passes = vec![9];
        assert!(!m.fits(30, SPINDLE), "equal lines do not ascend");
        m.operations[1].passes = vec![];
        assert!(!m.fits(30, SPINDLE), "an operation without a pass");
        let zero = JobMap {
            operations: vec![op(1, &[0])],
            references: None,
            marks: None,
        };
        assert!(!zero.fits(30, SPINDLE), "lines count from 1");
        assert!(!map().fits(30, LASER), "a laser map has no operations");
    }

    #[test]
    fn a_laser_map_has_marks_inside_the_job_and_two_points_apart() {
        assert!(laser().fits(40, LASER));
        assert!(
            !laser().fits(40, None),
            "a job of no mode is no laser job here: the caller names plain G-code as Laser"
        );
        assert!(!laser().fits(14, LASER), "the marks end past the text");
        let mut m = laser();
        m.marks = Some([0, 15]);
        assert!(!m.fits(40, LASER), "lines count from 1");
        m.marks = Some([9, 8]);
        assert!(!m.fits(40, LASER), "first after last");
        let mut m = laser();
        m.marks = None;
        assert!(!m.fits(40, LASER), "references without marks");
        m.references = None;
        assert!(!m.fits(40, LASER), "a laser map without marks says nothing");
        let mut m = laser();
        m.references = Some([
            [Millimetres(15.0), Millimetres(15.0)],
            [Millimetres(20.0), Millimetres(15.0)],
        ]);
        assert!(!m.fits(40, LASER), "the points are closer than 10 mm");
        m.references = Some([
            [Millimetres(f64::NAN), Millimetres(15.0)],
            [Millimetres(120.0), Millimetres(15.0)],
        ]);
        assert!(!m.fits(40, LASER), "a point must be finite");
        assert!(!laser().fits(40, SPINDLE), "a spindle map has operations");
    }

    #[test]
    fn the_marks_of_a_spindle_map_end_before_its_first_pass() {
        let mut m = map();
        m.references = laser().references;
        m.marks = Some([2, 4]);
        assert!(m.fits(30, SPINDLE));
        m.marks = Some([2, 5]);
        assert!(!m.fits(30, SPINDLE), "the last mark line is the first pass");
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
