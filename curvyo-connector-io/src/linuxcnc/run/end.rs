//! How a `LinuxCNC` file run ends: the reads (`get error`, `get estop`, `get machine`) that classify it.

use std::time::Duration;

use curvyo_connector_core::Event;

use super::{DRAIN_MAX, END_UNKNOWN, LINK_LOST, Out, Phase, Run, Status, WAIT_SETTLE};
use crate::linuxcnc::rsh::Reply;

impl Run {
    pub(super) fn on_ending(&mut self, reply: &Reply, at: Duration) -> Out {
        let mut out = Out::default();
        let Reply::Value(name, value) = reply else {
            return out;
        };
        match name.as_str() {
            "ERROR" if value == "OK" => self.ending.error_done = true,
            "ERROR" => {
                self.errors.push(value.clone());
                self.ending.reads += 1;
                if self.ending.reads >= DRAIN_MAX {
                    self.ending.error_done = true;
                } else {
                    out.write.push("get error".to_owned());
                }
            }
            "ESTOP" => self.ending.estop = Some(value == "ON"),
            "MACHINE" => self.ending.machine = Some(value == "ON"),
            _ => {}
        }
        let e = &self.ending;
        if e.error_done && e.estop.is_some() && e.machine.is_some() {
            self.finish(at, &mut out);
        }
        out
    }

    /// The run ended: the words say how.
    pub(super) fn finish(&mut self, at: Duration, out: &mut Out) {
        self.phase = Phase::Over;
        let elapsed_ms = self.elapsed_ms(at);
        if self.waiting {
            out.events.push(Event::ToolWait(false));
        }
        if self.stopping {
            out.events.push(Event::Stopped);
        } else if !self.errors.is_empty() {
            out.events.push(Event::JobInterrupted {
                elapsed_ms,
                detail: self.errors.join("; "),
            });
        } else if self.ending.estop == Some(true) {
            out.alarm = Some("E-stop");
            out.events.push(Event::Alarm {
                text: "E-stop".to_owned(),
            });
        } else if self.ending.machine == Some(false) {
            out.alarm = Some("Machine off");
            out.events.push(Event::Alarm {
                text: "Machine off".to_owned(),
            });
        } else if !self.ending.error_done
            || self.ending.estop.is_none()
            || self.ending.machine.is_none()
        {
            // Done needs `ERROR OK` read, E-stop off and the machine on: unread is not that.
            out.events.push(Event::JobInterrupted {
                elapsed_ms,
                detail: END_UNKNOWN.to_owned(),
            });
        } else {
            out.events.push(Event::JobFinished { elapsed_ms });
        }
    }

    /// What `halcmd` said of `iocontrol.0.tool-change` at `at` (`None`: it gave no answer).
    pub(in crate::linuxcnc) fn pin(&mut self, value: Option<bool>, at: Duration) -> Vec<Event> {
        self.pin_since = match value {
            Some(true) => self.pin_since.or(Some(at)),
            _ => None,
        };
        self.pin_confirmed = self
            .pin_since
            .is_some_and(|since| at.saturating_sub(since) >= WAIT_SETTLE);
        let mut out = Out::default();
        self.settle_wait(at, &mut out);
        out.events
    }

    /// TRUE for a while, while the program runs, is the wait; any other state of either is not.
    /// The wait begins at the line of its `M6`, not at the line before it that the controller reports.
    pub(super) fn settle_wait(&mut self, at: Duration, out: &mut Out) {
        let want = self.pin_confirmed
            && self.status == Some(Status::Running)
            && self.phase == Phase::Running;
        if want != self.waiting {
            self.waiting = want;
            if want && let Some(line) = self.wait_line() {
                self.at_job_line(line, at, out);
            }
            out.events.push(Event::ToolWait(want));
        }
    }

    /// The first job line at or after the one the controller reports that holds an `M6`. A line
    /// not yet read, or one still in the entry, means the head has not left the entry's lines (seen
    /// on the simulator: the reported line stayed in the entry through the wait of a continue, and
    /// 0 through the first change of a job): the wait is then the first `M6` from the job's first
    /// line.
    fn wait_line(&self) -> Option<u32> {
        let at = self
            .map
            .job_line(self.sampled)
            .unwrap_or(self.map.from_line);
        self.m6_lines.iter().copied().find(|line| *line >= at)
    }

    /// The link was lost: the run ends where it was, interrupted (or unrun when it had not begun).
    pub(in crate::linuxcnc) fn lost(&mut self, at: Duration) -> Vec<Event> {
        let was = std::mem::replace(&mut self.phase, Phase::Over);
        match was {
            Phase::Over => Vec::new(),
            _ if matches!(
                was,
                Phase::Gate
                    | Phase::Mode
                    | Phase::Drain(_)
                    | Phase::Open
                    | Phase::OpenError
                    | Phase::OpenProgram
                    | Phase::Baseline
            ) =>
            {
                vec![Event::StartRefused {
                    text: LINK_LOST.to_owned(),
                }]
            }
            _ => {
                let mut events = Vec::new();
                if self.waiting {
                    events.push(Event::ToolWait(false));
                }
                events.push(Event::JobInterrupted {
                    elapsed_ms: self.elapsed_ms(at),
                    detail: LINK_LOST.to_owned(),
                });
                events
            }
        }
    }
}
