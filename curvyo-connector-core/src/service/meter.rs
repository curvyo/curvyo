//! The spindle time and the cut length of one started job, fed with the commands the controller
//! reported done (`specs/zxzg-machine-maintenance` MM13, MM14): one meter per job, so a pause keeps
//! the spindle word, the pen and the position.

use std::sync::Arc;
use std::time::Duration;

use super::cut_length::CutMeter;
use super::measure::CutRun;
use super::spindle::SpindleClock;
use super::unit::CutMm;
use crate::message::{Dialect, State};

/// The meters of one job and how far its commands were fed.
#[derive(Debug, Clone)]
pub struct JobMeter {
    dialect: Dialect,
    text: Arc<str>,
    /// The byte where the next command begins.
    cursor: usize,
    /// The commands fed so far (job lines; a restart's skipped ones included).
    fed: u32,
    spindle: SpindleClock,
    cut: Option<CutMeter>,
}

impl JobMeter {
    /// The meter of a job of `dialect` with `text`, its plotter step `step_um` as `SubmitJob`
    /// carried it, started at its first line or restarted at `from_line` (the lines before it
    /// are read for their state only).
    #[must_use]
    pub fn new(dialect: Dialect, step_um: Option<u32>, text: Arc<str>, from_line: u32) -> Self {
        let cut = CutMeter::for_job(dialect, step_um, &text);
        let mut meter = Self {
            dialect,
            text,
            cursor: 0,
            fed: 0,
            spindle: SpindleClock::default(),
            cut,
        };
        while meter.fed + 1 < from_line {
            let Some(command) = meter.next_command() else {
                break;
            };
            if meter.dialect == Dialect::Gcode {
                meter.spindle.line(&command, Duration::ZERO);
            }
            if let Some(cut) = meter.cut.as_mut() {
                cut.skip(&command);
            }
        }
        meter
    }

    /// The next command of the text, as [`Dialect::command_count`] counts them.
    fn next_command(&mut self) -> Option<String> {
        let rest = self.text.get(self.cursor..)?;
        if rest.is_empty() {
            return None;
        }
        let end = self.dialect.command_end();
        let length = rest.bytes().position(|b| b == end);
        let command = &rest[..length.unwrap_or(rest.len())];
        self.cursor += length.map_or(rest.len(), |n| n + 1);
        self.fed += 1;
        Some(command.trim_end_matches('\r').to_owned())
    }

    /// The controller reported `line` commands done at `at`: the ones not fed yet count.
    pub fn progress(&mut self, line: u32, at: Duration) {
        while self.fed < line {
            let Some(command) = self.next_command() else {
                break;
            };
            if self.dialect == Dialect::Gcode {
                self.spindle.line(&command, at);
            }
            if let Some(cut) = self.cut.as_mut() {
                cut.command(&command);
            }
        }
    }

    /// A change of the job state at `at` (the spindle counts only while `Running`).
    pub fn observe(&mut self, before: State, after: State, at: Duration) {
        self.spindle.observe(before, after, at);
    }

    /// The spindle seconds and the cut length since the last call, up to `at`.
    pub fn take(&mut self, at: Duration) -> (u64, CutRun) {
        let spindle = self.spindle.take(at);
        let cut = match self.cut.as_mut() {
            Some(cut) => CutRun::Measured(CutMm(cut.take())),
            None => CutRun::NotMeasured,
        };
        (spindle, cut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn ac33_the_commands_count_as_the_controller_reports_them() {
        let text: Arc<str> = "IN;\nPU0,0;\nPD4000,0;\nPD4000,4000;\nPU;\n".into();
        let mut meter = JobMeter::new(Dialect::Hpgl, None, text, 0);
        meter.progress(3, secs(1));
        assert_eq!(meter.take(secs(1)), (0, CutRun::Measured(CutMm(100))));
        meter.progress(3, secs(2));
        meter.progress(9, secs(3));
        assert_eq!(meter.take(secs(3)), (0, CutRun::Measured(CutMm(100))));
    }

    #[test]
    fn ac31_a_cnc_job_counts_its_spindle_through_a_pause() {
        let text: Arc<str> = "M3 S10000\nG0 Z5\nG1 Z-1 F100\nG1 X10\nM5\n".into();
        let mut meter = JobMeter::new(Dialect::Gcode, None, text, 0);
        meter.observe(State::Ready, State::Running, secs(0));
        meter.progress(2, secs(0));
        meter.observe(State::Running, State::Paused, secs(100));
        assert_eq!(meter.take(secs(100)).0, 100);
        meter.observe(State::Paused, State::Running, secs(700));
        meter.progress(5, secs(800));
        let done = State::Done {
            result: crate::message::JobResult::Completed,
        };
        meter.observe(State::Running, done, secs(900));
        assert_eq!(meter.take(secs(900)), (100, CutRun::Measured(CutMm(10))));
    }

    #[test]
    fn a_restart_reads_the_lines_before_its_own_for_their_state_only() {
        let text: Arc<str> = "M3 S1\nG1 Z0\nG1 Z-1\nG1 X50\nG1 X100\n".into();
        // From line 5: the spindle is on, the tool down at X50; only the last 50 mm count.
        let mut meter = JobMeter::new(Dialect::Gcode, None, text, 5);
        meter.observe(State::Ready, State::Running, secs(0));
        meter.progress(5, secs(10));
        assert_eq!(meter.take(secs(10)), (10, CutRun::Measured(CutMm(50))));
    }

    #[test]
    fn ac34_a_gpgl_job_without_its_step_is_not_measured() {
        let text: Arc<str> = "M0,0\u{3}D0,100\u{3}".into();
        let mut meter = JobMeter::new(Dialect::Gpgl, None, text, 0);
        meter.progress(2, secs(1));
        assert_eq!(meter.take(secs(1)), (0, CutRun::NotMeasured));
    }
}
