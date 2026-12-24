//! How the job machine runs the tool-change guide (`specs/3q0n` slice 7, ADR bnmk): the plan of
//! the held job, one guide per run, the Resume and the rows' presses gated by it, the actions it
//! asks for as commands, and what ends it.

use uuid::Uuid;

use super::{ControllerCommand, Event, Machine, Output, Peer};
use crate::change_guide::{ChangePlan, ChangeRefusal, Guide, GuideAction, GuideEvent, Row};
use crate::jog::ZeroAxes;
use crate::message::{ErrorCode, State};

impl Machine {
    /// `SubmitChangePlan`: the plan of the held job or of a job waiting in the list, kept with
    /// the job until it is dropped, so a job sent behind a running one and a restarted one
    /// keep theirs.
    pub(super) fn submit_plan(&mut self, job_id: Uuid, plan: ChangePlan, out: &mut Output) {
        if self.blocks.contains_key(&job_id) {
            // The connector plans the change of a canonical job from its own translation (S1-C23).
            Self::error(
                out,
                ErrorCode::UnexpectedMessage,
                "The connector plans the tool change of a canonical job",
            );
            return;
        }
        let held = self
            .held
            .as_ref()
            .filter(|h| self.state == State::Ready && h.job.job_id == job_id)
            .map(|h| std::sync::Arc::clone(&h.job.text));
        let text = held.or_else(|| {
            self.list
                .get(job_id)
                .map(|i| std::sync::Arc::clone(&i.text))
        });
        let Some(text) = text else {
            if self.held.is_some() && self.state == State::Ready {
                Self::error(out, ErrorCode::UnknownJob, "No job with this id is held.");
            } else {
                Self::wrong_state(out);
            }
            return;
        };
        if plan.fits(&text) {
            self.change_plans.insert(job_id, plan);
            if self.list.get(job_id).is_some() {
                self.plan_all();
            }
            // The answer: the connector holds the plan and runs the guide.
            out.messages.push(self.status());
        } else {
            Self::error(
                out,
                ErrorCode::Malformed,
                "The plan names a line that is no hold of the job.",
            );
        }
    }

    /// Forgets the plans and maps of jobs that are neither held, nor waiting, nor interrupted.
    pub(super) fn prune_plans(&mut self) {
        let known: Vec<Uuid> = self.change_plans.keys().copied().collect();
        for id in known {
            if !self.knows(id) {
                self.change_plans.remove(&id);
            }
        }
        let tabled: Vec<Uuid> = self.blocks.keys().copied().collect();
        for id in tabled {
            if !self.knows(id) {
                self.blocks.remove(&id);
            }
        }
        let mapped: Vec<Uuid> = self.job_maps.keys().copied().collect();
        for id in mapped {
            if !self.knows(id) {
                self.job_maps.remove(&id);
            }
        }
    }

    /// Whether the held job has a plan and the machine is not homed: its `Start` is refused with
    /// `HomeRequired`, because every position of the plan is a machine position (S7-C23).
    pub(super) fn plan_needs_home(&self) -> bool {
        !self.homed
            && self
                .held
                .as_ref()
                .is_some_and(|h| self.change_plans.contains_key(&h.job.job_id))
    }

    /// The commands that go before a job's `Start`: the guide begins and the controller side
    /// learns where the measuring lines are, so it keeps the job held when the probe fails.
    pub(super) fn begin_guide(&mut self, job_id: Uuid, out: &mut Output) {
        self.guide = None;
        self.stopped_at = None;
        self.ended_length = None;
        // A job start uses up the proof: a Z written for this job proves nothing for another.
        self.forget_measure();
        let Some(plan) = self.change_plans.get(&job_id).cloned() else {
            return;
        };
        let length = self.held.as_ref().and_then(|h| h.length);
        let ranges = plan
            .changes
            .iter()
            .filter_map(|c| c.measure.map(|m| (m.first, m.last)))
            .collect();
        out.commands.push(ControllerCommand::ChangeRanges(ranges));
        self.guide = Some(match length {
            Some(l) => Guide::with_length(plan, l),
            None => Guide::new(plan),
        });
    }

    /// The hold at the `M0` after `answered` lines was reported: the guide shows its change.
    pub(super) fn guide_hold_reached(&mut self, answered: u32, out: &mut Output) {
        let Some(guide) = self.guide.as_mut() else {
            return;
        };
        let actions = guide.step(GuideEvent::HoldReached {
            line: answered.saturating_add(1),
        });
        self.carry_out(actions, out);
    }

    fn carry_out(&mut self, actions: Vec<GuideAction>, out: &mut Output) {
        for action in actions {
            match action {
                GuideAction::Send(line) => out.commands.push(ControllerCommand::ChangeLine(line)),
                GuideAction::ReadOffsets => out.commands.push(ControllerCommand::ChangeOffsets),
                GuideAction::Replay {
                    first,
                    last,
                    safe_z,
                } => {
                    out.commands.push(ControllerCommand::ChangeReplay {
                        first,
                        last,
                        safe_z,
                    });
                    self.set(State::Running, out);
                }
                GuideAction::Resume { to_safe_z } => {
                    out.commands
                        .push(ControllerCommand::ResumePlanned { to_safe_z });
                    if !self.confirm {
                        self.set(State::Running, out);
                    }
                }
                GuideAction::Log(line) => out.change_log.push(line),
            }
        }
    }

    fn refuse(out: &mut Output, refusal: &ChangeRefusal) {
        let (code, text) = match refusal {
            ChangeRefusal::NotHere => (
                ErrorCode::WrongState,
                "There is no such row to press.".to_owned(),
            ),
            ChangeRefusal::NotOffered => (
                ErrorCode::ChangeNotConfirmed,
                "The machine has not stopped yet.".to_owned(),
            ),
            ChangeRefusal::Open(row) => (
                ErrorCode::ChangeNotConfirmed,
                format!("Confirm {} first.", row.key()),
            ),
            ChangeRefusal::Failed(_) => (
                ErrorCode::ChangeNotConfirmed,
                "The change stands for a failure.".to_owned(),
            ),
        };
        Self::error(out, code, &text);
    }

    /// `Resume` at a planned hold: the last row of the hold, refused until every row before it
    /// stands; at a hold whose guide ended, refused. True when the guide took the message. Who
    /// may send it is `admit`'s and the start rule's: under the owner rule a member's Resume
    /// waits and comes here with the owner who confirmed it.
    pub(super) fn guide_resume(&mut self, peer: &Peer, out: &mut Output) -> bool {
        let guided = self
            .guide
            .as_ref()
            .is_some_and(|g| g.at_hold() || g.failed());
        if !guided {
            if self.at_planned_hold() {
                // The job stands at a hold of its plan but the guide ended: nothing passes it.
                Self::refuse(out, &ChangeRefusal::NotHere);
                out.messages.push(self.status());
                return true;
            }
            return false;
        }
        let Some(guide) = self.guide.as_mut() else {
            return false;
        };
        match guide.resume(&peer.name) {
            Ok(actions) => self.carry_out(actions, out),
            Err(refusal) => Self::refuse(out, &refusal),
        }
        out.messages.push(self.status());
        true
    }

    /// Whether the job stands at an `M0` its plan names as a hold.
    fn at_planned_hold(&self) -> bool {
        let Some(held) = self.held.as_ref().filter(|_| self.change_hold.is_some()) else {
            return false;
        };
        self.change_plans
            .get(&held.job.job_id)
            .is_some_and(|plan| plan.locate(held.line.saturating_add(1)).is_some())
    }

    /// `ConfirmChangeRow`: an owner presses a You row.
    pub(super) fn confirm_row(&mut self, row: Row, peer: &Peer, out: &mut Output) {
        if self.stop_pending {
            // A Stop the controller has not confirmed ended the change already (S7-C17).
            Self::wrong_state(out);
            return;
        }
        let Some(guide) = self.guide.as_mut() else {
            Self::wrong_state(out);
            return;
        };
        match guide.confirm(row, &peer.name) {
            Ok(actions) => self.carry_out(actions, out),
            Err(refusal) => Self::refuse(out, &refusal),
        }
        out.messages.push(self.status());
    }

    /// `RetryChange`: the probe again.
    pub(super) fn retry_change(&mut self, out: &mut Output) {
        if self.stop_pending {
            Self::wrong_state(out);
            return;
        }
        let Some(guide) = self.guide.as_mut() else {
            Self::wrong_state(out);
            return;
        };
        match guide.retry() {
            Ok(actions) => self.carry_out(actions, out),
            Err(refusal) => Self::refuse(out, &refusal),
        }
        out.messages.push(self.status());
    }

    /// What the controller side tells the guide: a probe contact, a failed probe, the `$#`
    /// offset, and the parts of a report that only the guide reads.
    pub(super) fn guide_event(&mut self, event: &Event, out: &mut Output) -> bool {
        let Some(guide) = self.guide.as_mut() else {
            return false;
        };
        let step = match event {
            Event::ChangeProbe(None) => return true,
            Event::ChangeProbe(Some(at)) => GuideEvent::Probe(at.map(|m| m.0)),
            Event::ChangeTlo(z) => GuideEvent::Tlo(*z),
            Event::ChangeReport {
                spindle_on,
                probe_pin,
            } => GuideEvent::Report {
                mpos: self.mpos.map(|p| p.map(|m| m.0)),
                wco: self.wco.map(|p| p.map(|m| m.0)),
                spindle_on: *spindle_on,
                probe_pin: *probe_pin,
            },
            Event::ChangeProbeFailed { text } => {
                guide.step(GuideEvent::ProbeFailed(text.clone()));
                if self.state == State::Running {
                    self.change_hold = Some("Probe did not touch".to_owned());
                    self.set(State::Paused, out);
                } else {
                    out.messages.push(self.status());
                }
                return true;
            }
            _ => return false,
        };
        let actions = guide.step(step);
        self.carry_out(actions, out);
        out.messages.push(self.status());
        true
    }

    /// A jog, a path, Home or Zero Z the message took during a planned hold: the guide notes the
    /// move, and Zero Z in a sensor change clears the offset first.
    pub(super) fn note_motion(&mut self, out: &mut Output) {
        let Some(guide) = self.guide.as_mut().filter(|g| g.at_hold()) else {
            return;
        };
        let mut commands = Vec::with_capacity(out.commands.len() + 1);
        for command in std::mem::take(&mut out.commands) {
            match &command {
                ControllerCommand::Jog { .. }
                | ControllerCommand::JogHold { .. }
                | ControllerCommand::MovePath { .. }
                | ControllerCommand::GoTo { .. } => {
                    guide.step(GuideEvent::Jogged);
                }
                ControllerCommand::Home => {
                    guide.step(GuideEvent::Homed);
                }
                ControllerCommand::SetZero { axes } if *axes == ZeroAxes::Z => {
                    // `G49` before the zero, the new reference's `G43.1 Z0` and `$#` after it.
                    let mut actions = guide.step(GuideEvent::ZeroZ).into_iter();
                    if let Some(GuideAction::Send(line)) = actions.next() {
                        commands.push(ControllerCommand::ChangeLine(line));
                    }
                    commands.push(command);
                    for action in actions {
                        match action {
                            GuideAction::Send(line) => {
                                commands.push(ControllerCommand::ChangeLine(line));
                            }
                            GuideAction::ReadOffsets => {
                                commands.push(ControllerCommand::ChangeOffsets);
                            }
                            _ => {}
                        }
                    }
                    continue;
                }
                _ => {}
            }
            commands.push(command);
        }
        out.commands = commands;
    }

    /// The controller reports a door open, check mode or sleep while a change runs (also during
    /// a jog or Home of its hold): the change ends, and a job that runs, holds or waits for its
    /// resume stops as for Stop, so no row stands and nothing resumes (S7-C17). True when the job
    /// was stopped.
    pub(super) fn busy_word_ends_change(&mut self, out: &mut Output) -> bool {
        let busy = self
            .word
            .as_deref()
            .is_some_and(|word| super::BUSY_WORDS.contains(&word));
        let changing = self
            .guide
            .as_ref()
            .is_some_and(|g| g.at_hold() || g.measuring() || g.failed());
        if !busy || !changing || self.stop_pending {
            return false;
        }
        // Without its guide a planned hold passes nothing (`at_planned_hold`), whatever the state.
        self.end_guide();
        if self.waits_for_resume() {
            // A resume that waits for an owner is a paused job: it stops through the controller.
            self.state = State::Paused;
            self.requester = None;
        }
        if !matches!(self.state, State::Running | State::Paused) {
            return false;
        }
        self.control(&crate::message::Message::Stop, out);
        true
    }

    /// The job ended, was stopped or lost: the guide and its rows are gone.
    pub(super) fn end_guide(&mut self) {
        if let Some(mut guide) = self.guide.take() {
            guide.end();
            self.ended_length = guide.length().or(self.ended_length);
            // A change that finished leaves no record; the one that was cut off does (S9-C19).
            if let Some(stop) = guide.stopped_at() {
                self.stopped_at = Some(stop.clone());
            }
        }
    }
}
