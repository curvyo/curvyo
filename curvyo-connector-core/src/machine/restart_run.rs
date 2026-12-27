//! How a continue runs: the lines it sends to the controller, up to the head standing at the line (`specs/0118` adrs R7, R8; `specs/x0k2-continue-job` adrs X4).

use super::entry_plan::RETRACT_UNKNOWN;
use super::{ControllerCommand, Event, ListLog, Machine, Output, count};
use crate::job_list::Item;
use crate::message::{JobMode, Message, State};
use crate::millimetres::Millimetres;
use crate::restart;

impl Machine {
    /// The restart goes to the controller: the entry lines, then the job from its line.
    pub(super) fn run_restart(&mut self, out: &mut Output) {
        let Some(held) = self.held.as_ref() else {
            return;
        };
        let job_id = held.job.job_id;
        let Some((line, modal)) = held
            .from_line
            .and_then(|line| Some((line, self.plan(job_id)?.point(line)?.1.modal.clone())))
        else {
            return self.give_back(None, out);
        };
        // A shifted job goes to the entry's shifted place: the first line after it runs on from
        // there (adrs X12).
        let mut modal = modal;
        if let Some(moved) = &held.sent {
            if let [Some(x), Some(y), _] = modal.position {
                let at = moved.map.point([x, y]);
                modal.position[0] = Some(at[0]);
                modal.position[1] = Some(at[1]);
            } else if moved.map.turn().is_identity() {
                for (slot, by) in modal.position.iter_mut().zip(moved.map.shift()) {
                    *slot = slot.map(|v| v + by);
                }
            }
        }
        let modal = &modal;
        let z_now = self
            .mpos
            .zip(self.wco)
            .map(|(machine, offset)| machine[2].0 - offset[2].0);
        let [x, y, _] = modal.position;
        let length = held.length;
        let entry = if held.job.mode == Some(JobMode::Spindle) {
            let Some(retract) = self.retract(job_id, modal) else {
                return self.give_back(Some(RETRACT_UNKNOWN.to_owned()), out);
            };
            if let Some(cause) = self.tool_mismatch(modal) {
                return self.give_back(Some(cause), out);
            }
            match (crate::canonical::row(self.family).entry, length) {
                (crate::canonical::Entry::LinuxCnc, _) => restart::linuxcnc_entry(modal, retract),
                (crate::canonical::Entry::Plain(dialect), _) => {
                    restart::plain_entry(modal, retract, dialect)
                }
                (crate::canonical::Entry::MillOrSensor, Some(length)) => {
                    restart::sensor_entry(modal, retract, length.offset)
                }
                (crate::canonical::Entry::MillOrSensor, None) => {
                    restart::mill_entry(modal, retract)
                }
            }
        } else {
            restart::entry(modal, z_now)
        };
        let start = ControllerCommand::StartAt {
            job_id,
            from_line: line,
            entry,
            target: [
                Millimetres(x.unwrap_or_default()),
                Millimetres(y.unwrap_or_default()),
            ],
            homed: self.homed,
        };
        // The plan survives the restart: the guide runs the changes after the restart line.
        self.begin_guide(job_id, out);
        out.commands.push(start);
        self.entering = true;
        self.set(State::Running, out);
    }

    /// Why a `LinuxCNC` continue cannot go on: the tool in the spindle is not the job's at the
    /// line (the entry's `G43` would take the other tool's length).
    fn tool_mismatch(&self, modal: &crate::modal::Modal) -> Option<String> {
        let row = crate::canonical::row(self.family);
        if !row.tool_from_controller {
            return None;
        }
        match (modal.tool, self.tool_in_spindle) {
            (Some(want), Some(have)) if i64::from(want) != have => Some(format!(
                "Tool {have} is in the spindle, the job is at tool {want}"
            )),
            // The job is at a tool and the controller has not said which one stands: `G43` would
            // take any tool's length.
            (Some(_), None) => Some(format!(
                "{} did not report the tool in the spindle",
                row.name
            )),
            _ => None,
        }
    }

    /// The entry goes back to the list as it was, nothing has burned: no job result.
    fn take_back(&mut self, out: &mut Output) -> Option<u32> {
        let item = self.back.take()?;
        let line = self.held.as_ref().and_then(|h| h.from_line).unwrap_or(0);
        self.entering = false;
        self.held = None;
        self.requester = None;
        self.stop_pending = false;
        self.pause_pending = false;
        out.list_log.push(ListLog::RestartReturned {
            job_id: item.entry.job_id,
            name: item.entry.name.clone(),
            line,
        });
        self.list.push(item);
        Some(line)
    }

    /// Back to `Idle` with the entry in the list and `detail`, or "Not started: Continue from
    /// line <n>".
    pub(super) fn give_back(&mut self, detail: Option<String>, out: &mut Output) {
        let Some(line) = self.take_back(out) else {
            return;
        };
        let detail =
            detail.unwrap_or_else(|| format!("Not started: Continue from line {}", count(line)));
        self.set_with(State::Idle, detail, false, out);
    }

    /// The events that end a restart before its line, or tell that it reached it; true when the
    /// event was taken here.
    pub(super) fn before_line(&mut self, event: &Event, out: &mut Output) -> bool {
        if self.back.is_none() {
            return false;
        }
        match event {
            Event::Message(Message::Stop, _) => match self.state {
                State::AwaitingLocalStart => self.give_back(None, out),
                State::Running | State::Paused => {
                    if !self.stop_pending {
                        out.commands.push(ControllerCommand::Stop);
                        if self.confirm {
                            self.stop_pending = true;
                            out.messages.push(self.status());
                        } else {
                            self.give_back(None, out);
                        }
                    }
                }
                _ => return false,
            },
            Event::Stopped if self.stop_pending => self.give_back(None, out),
            Event::StartRefused { text } if self.entering => {
                let detail = format!("Not started: {text}");
                self.give_back(Some(detail), out);
            }
            Event::JobInterrupted { detail, .. } if self.entering => {
                self.give_back(Some(detail.clone()), out);
            }
            Event::JobFailed { .. } => self.give_back(None, out),
            Event::JobFailedWith { detail, .. } => self.give_back(Some(detail.clone()), out),
            Event::Alarm { .. } => {
                // The alarm is shown as any; the entry waits in the list, the chain is untouched.
                let _line = self.take_back(out);
                self.state = State::Idle;
                return false;
            }
            Event::ControllerLost | Event::ControllerLostWith { .. } | Event::StopUnconfirmed => {
                let text = match event {
                    Event::ControllerLostWith { detail } => detail.clone(),
                    Event::StopUnconfirmed => "Could not confirm the machine stopped".to_owned(),
                    _ => "Lost the controller".to_owned(),
                };
                let _line = self.take_back(out);
                self.state = State::Idle;
                self.lose(Some(&text), out);
            }
            Event::EntryReached if self.entering => {
                self.reached();
                out.messages.push(self.status());
            }
            Event::JobFinished { .. } => {
                self.reached();
                return false;
            }
            _ => return false,
        }
        true
    }

    /// The head stands at the line: from now on the run is a job as any.
    fn reached(&mut self) {
        self.entering = false;
        self.back = None;
        self.plan_all();
    }

    /// The entry a restart that has not reached its line keeps for the list.
    pub(super) fn returning(&self) -> Option<&Item> {
        self.back.as_ref()
    }
}
