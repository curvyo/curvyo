//! How the job machine takes a continue at an entry point: its causes, the move to the point, an
//! end before it (`specs/0118` 2e, adrs R7, R8; `specs/0132` criterion 12; `specs/x0k2` adrs X4).

use uuid::Uuid;

use super::entry_plan::{Plan, Source};
use super::list::EntryKind;
use super::{
    BUSY_WORDS, ControllerCommand, Event, Held, ListLog, Machine, Output, Peer, People, StartRule,
    Waiting, count,
};
use crate::admin::Role;
use crate::assembly::Job;
use crate::job_list::Item;
use crate::message::{ErrorCode, JobKind, JobMode, ListEntry, Message, State};
use crate::millimetres::Millimetres;
use crate::restart::{self, Now};

/// Whether the interrupted job drives a spindle. The job's own mode is stored with its entry, so it
/// stays true when the machine has changed since; the controller's laser mode says nothing here (a
/// spindle controller reports it on).
fn mill(item: &Item) -> bool {
    item.entry.shape().mode == Some(JobMode::Spindle)
}

/// How far below the top of the Z travel a retract without a change plan stops: the top is where
/// the limit switch trips, and a homed GRBL stands its pull-off (`$27`, 1 mm as shipped) below it.
const TOP_CLEARANCE: Millimetres = Millimetres(2.0);

impl Machine {
    /// Computes the plan of every interrupted entry again (an entry came, or the planner size).
    pub(super) fn plan_all(&mut self) {
        let blocks = self.planner;
        let kept = self
            .back
            .as_ref()
            .and_then(|b| self.plan(b.entry.job_id))
            .cloned();
        self.plans = self
            .list
            .items()
            .iter()
            .filter_map(|item| Plan::of(item, blocks, &self.source(item)))
            .chain(kept)
            .collect();
    }

    fn plan(&self, job_id: Uuid) -> Option<&Plan> {
        self.plans.iter().find(|p| p.job_id == job_id)
    }

    /// What the entry points of `item` are computed from: its map and change plan if it has them.
    fn source(&self, item: &Item) -> Source<'_> {
        Source {
            map: self.job_maps.get(&item.entry.job_id),
            change: self.change_plans.get(&item.entry.job_id),
            mill: mill(item),
        }
    }

    /// Why the machine cannot take a restart now, in the order of `specs/0118` ux-notes W68 after
    /// the job text: the state, the controller's word, the laser mode, the position.
    fn machine_cause(&self, item: &Item) -> Option<String> {
        let state = match self.state {
            State::Idle | State::Done { .. } => None,
            State::Ready => Some("Another job is ready".to_owned()),
            State::Running | State::Paused => Some("A job is running".to_owned()),
            State::Receiving => Some("Sending".to_owned()),
            State::Homing => Some("Homing".to_owned()),
            State::Jogging => Some("Jogging".to_owned()),
            State::Framing => Some("Framing".to_owned()),
            State::Focusing => Some("Focus point".to_owned()),
            State::Pulsing => Some("Pulse".to_owned()),
            State::AwaitingLocalStart => Some(match (self.shown_requester(), self.waiting) {
                (Some(r), Waiting::Home) => format!("Home requested by {r}"),
                (Some(r), Waiting::Frame) => format!("Frame requested by {r}"),
                (Some(r), _) => format!("{r} waits for an owner to confirm"),
                (None, _) => "Waiting for the start at the machine".to_owned(),
            }),
            State::Alarm => Some("Alarm".to_owned()),
            State::NoController => Some("No controller".to_owned()),
        };
        let word = || {
            self.word
                .as_deref()
                .filter(|w| BUSY_WORDS.contains(w))
                .map(|w| format!("Controller state: {w}"))
        };
        let laser = || {
            if self.laser_off {
                Some("Laser mode is off ($32=0)".to_owned())
            } else if self.laser_unknown {
                Some("Laser mode unknown ($32 not read)".to_owned())
            } else {
                None
            }
        };
        let now = Now {
            homed: self.homed,
            machine: self.mpos,
            offset: self.wco,
            unbroken: self.unbroken(item.entry.job_id),
        };
        let position = || {
            restart::position(item.entry.stop.as_ref(), &now)
                .err()
                .map(str::to_owned)
        };
        // A spindle restart retracts in machine coordinates (`G53`), so the machine must be homed;
        // a Stop-and-same-place proof is enough for a laser only.
        let homed = || (mill(item) && !self.homed).then(|| "Not homed".to_owned());
        state
            .or_else(word)
            .or_else(laser)
            .or_else(position)
            .or_else(homed)
    }

    /// The machine Z a spindle restart retracts to: the job's change plan's safe Z, else
    /// [`TOP_CLEARANCE`] below the top of the Z travel the controller named (the top is 0 for
    /// GRBL's `[-$132, 0]` when it has not).
    fn retract_z(&self, job_id: Uuid) -> Millimetres {
        self.change_plans.get(&job_id).map_or_else(
            || {
                let top = self.travel.and_then(|t| t.z).map_or(0.0, |[_, top]| top);
                Millimetres(top - TOP_CLEARANCE.0)
            },
            |plan| plan.safe_z,
        )
    }

    /// The first cause that refuses a continue of `item` at `line` now; `None` when it would run:
    /// why no point is released, the tool changes, the state, the controller's word, the laser
    /// mode, the position.
    fn restart_cause(&self, plan: &Plan, line: u32, item: &Item) -> Option<String> {
        let changes = || {
            self.change_plans
                .get(&item.entry.job_id)
                .and_then(|p| p.restart_refusal(line))
                .map(str::to_owned)
        };
        plan.cause
            .clone()
            .or_else(changes)
            .or_else(|| self.machine_cause(item))
    }

    /// Adds the proposed line, its cause, the entry points and the crash flag to the interrupted
    /// entries.
    pub(super) fn decorate(&self, entries: &mut [ListEntry]) {
        for shown in entries.iter_mut().filter(|e| e.interrupted_at.is_some()) {
            let Some(item) = self.list.get(shown.job_id) else {
                continue;
            };
            shown.line_approximate = item.entry.stop.as_ref().is_none_or(|s| !s.exact);
            if let Some(plan) = self.plan(shown.job_id) {
                shown.restart_line = Some(plan.line);
                shown.restart_cause = self.restart_cause(plan, plan.line, item);
                shown.entry_points = plan.shown();
            }
        }
    }

    /// `RestartFromLine { job_id, line }` from `peer`: a continue at the proposed point, stale
    /// when `line` is no longer it.
    pub(super) fn restart_from_line(
        &mut self,
        job_id: Uuid,
        line: u32,
        peer: &Peer,
        out: &mut Output,
    ) {
        let proposed = self.plan(job_id).map(|p| p.line);
        self.continue_at(job_id, (line, proposed == Some(line)), peer, out);
    }

    /// `ContinueJob { job_id, line }` from `peer`: `line` must be a released point now.
    pub(super) fn continue_job(&mut self, job_id: Uuid, line: u32, peer: &Peer, out: &mut Output) {
        let released = self
            .plan(job_id)
            .is_some_and(|p| p.point(line).is_some() || (p.points.is_empty() && p.line == line));
        self.continue_at(job_id, (line, released), peer, out);
    }

    /// The continue of both messages; `line` is the one asked for and whether it is still offered.
    fn continue_at(
        &mut self,
        job_id: Uuid,
        (line, offered): (u32, bool),
        peer: &Peer,
        out: &mut Output,
    ) {
        let Some(kind) = self.continue_gate(job_id, (line, offered), peer, out) else {
            return;
        };
        let Some(item) = self.list.remove(job_id) else {
            return;
        };
        if peer.role == Role::Owner {
            self.note = None;
        }
        out.list_log.push(ListLog::Continued {
            job_id,
            name: item.entry.name.clone(),
            line,
            kind,
            by: peer.name.clone(),
        });
        self.held = Some(Held {
            job: Job {
                job_id,
                name: item.entry.name.clone(),
                kind: JobKind::Job,
                dialect: item.entry.dialect,
                mode: item.entry.shape().mode,
                text: std::sync::Arc::clone(&item.text),
            },
            sha256: item.entry.sha256.clone(),
            lines: item.entry.lines,
            line: line - 1,
            elapsed_ms: 0,
            people: People {
                sent_by: item.entry.sent_by.clone(),
                started_by: Some(peer.name.clone()),
                confirmed_by: None,
            },
            from_line: Some(line),
        });
        self.back = Some(item);
        if self.options.start_rule == StartRule::LocalPress {
            self.waiting = Waiting::Restart;
            self.set(State::AwaitingLocalStart, out);
        } else {
            self.run_restart(out);
        }
    }

    /// The checks of a continue in the order of the causes: the job, the owner, the line, home,
    /// then the first cause; the kind of the entry when it passes, else the error is in `out`.
    fn continue_gate(
        &mut self,
        job_id: Uuid,
        (line, offered): (u32, bool),
        peer: &Peer,
        out: &mut Output,
    ) -> Option<EntryKind> {
        let Some(item) = self
            .list
            .get(job_id)
            .filter(|i| i.entry.interrupted_at.is_some())
        else {
            Self::error(
                out,
                ErrorCode::UnknownJob,
                "No interrupted job with this id.",
            );
            return None;
        };
        if self.options.start_rule == StartRule::OwnerConfirms && peer.role == Role::Member {
            Self::error(out, ErrorCode::OwnerRequired, "Only an owner may continue.");
            return None;
        }
        let Some(plan) = self.plan(job_id).filter(|_| offered) else {
            // The entry changed under the press: the app gets the list as it is now.
            Self::wrong_state(out);
            self.refresh_list(out);
            return None;
        };
        if self.refuses_unhomed(out) {
            return None;
        }
        // Every position of a plan is a machine position, and a spindle restart retracts in
        // machine coordinates: both restart homed only.
        if !self.homed && (self.change_plans.contains_key(&job_id) || mill(item)) {
            Self::error(out, ErrorCode::HomeRequired, "Home the machine first");
            return None;
        }
        if let Some(cause) = self.restart_cause(plan, line, item) {
            Self::error(out, ErrorCode::WrongState, &cause);
            return None;
        }
        Some(
            plan.point(line)
                .map_or(EntryKind::Proposed, |(at, _)| EntryKind::at(at)),
        )
    }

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
        let modal = &modal;
        let z_now = self
            .mpos
            .zip(self.wco)
            .map(|(machine, offset)| machine[2].0 - offset[2].0);
        let [x, y, _] = modal.position;
        let entry = if held.job.mode == Some(JobMode::Spindle) {
            restart::mill_entry(modal, self.retract_z(job_id))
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
    fn give_back(&mut self, detail: Option<String>, out: &mut Output) {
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
