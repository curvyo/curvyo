//! How a `LinuxCNC` file run opens, step by step until `set run`.

use std::time::Duration;

use super::{LINE_SETTLE, OFF, Out, Phase, Run, STEP_TIMEOUT};
use crate::linuxcnc::rsh::Reply;

impl Run {
    pub(super) fn on_gate(&mut self, reply: &Reply, at: Duration) -> Out {
        let Reply::Value(name, value) = reply else {
            return Out::default();
        };
        match (name.as_str(), value.as_str()) {
            ("ESTOP", v) => self.gate.0 = Some(v == "ON"),
            ("MACHINE", v) => self.gate.1 = Some(v == "ON"),
            _ => {}
        }
        let (Some(estop), Some(machine)) = self.gate else {
            return Out::default();
        };
        if estop || !machine {
            return self.refuse(OFF);
        }
        self.phase = Phase::Mode;
        self.deadline = at + STEP_TIMEOUT;
        Out {
            write: vec!["set enable EMCTOO".to_owned(), "set mode auto".to_owned()],
            ..Out::default()
        }
    }

    /// The file the controller reports must be the one just written, else another file would run.
    pub(super) fn on_open_program(&mut self, reply: &Reply, at: Duration) -> Out {
        match reply {
            Reply::Value(name, path) if name == "PROGRAM" => {
                if *path == self.path {
                    self.step(Phase::Baseline, at, "get program_line".into())
                } else {
                    self.refuse("LinuxCNC did not open the job file")
                }
            }
            _ => Out::default(),
        }
    }

    /// The line counter before the run: a count left over from the last program is not progress.
    pub(super) fn on_baseline(&mut self, reply: &Reply, at: Duration) -> Out {
        match reply {
            Reply::Value(name, value) if name == "PROGRAM_LINE" => {
                self.stale = value.parse().ok();
                self.step(Phase::RunCmd, at, "set run".into())
            }
            _ => Out::default(),
        }
    }

    pub(super) fn on_run_command(&mut self, reply: &Reply, at: Duration) -> Out {
        match reply {
            Reply::Ack(w) if w == "RUN" => {
                self.phase = Phase::Running;
                self.started = at;
                self.line_from = at + LINE_SETTLE;
                self.next_poll = at;
                Out::default()
            }
            Reply::Nak(w) if w == "RUN" => self.no_control(),
            _ => Out::default(),
        }
    }
}
