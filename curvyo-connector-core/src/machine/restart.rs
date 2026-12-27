//! How the job machine takes a continue at an entry point: its causes, its gate and the retract
//! it needs (`specs/0118` 2e, adrs R7, R8; `specs/0132` criterion 12; `specs/x0k2` adrs X4).

use uuid::Uuid;

use super::entry_plan::{Plan, RETRACT_UNKNOWN, Source};
use super::list::EntryKind;
use super::tool::{NOT_MEASURED, ToolRun};
use super::workpiece::{Applied, Confirmed, Moved};
use super::{BUSY_WORDS, Held, ListLog, Machine, Output, Peer, People, StartRule, Waiting};
use crate::admin::Role;
use crate::assembly::Job;
use crate::job_list::Item;
use crate::message::{ErrorCode, JobKind, JobMode, ListEntry, State};
use crate::millimetres::Millimetres;
use crate::modal::Modal;
use crate::restart::{self, Now, Retract};

/// Whether the interrupted job drives a spindle. The job's own mode is stored with its entry, so it
/// stays true when the machine has changed since; the controller's laser mode says nothing here (a
/// spindle controller reports it on).
pub(super) fn mill(item: &Item) -> bool {
    item.entry.shape().mode == Some(JobMode::Spindle)
}

/// The cause of an entry whose position a machine without homing lost: not a refusal but the
/// Workpiece step (`specs/x0k2-continue-job` criterion 20); the press clears it with the confirm.
pub(super) const POSITION_UNKNOWN: &str = "Position unknown";

/// The cause of an entry with a stored change plan on a machine that cannot home: its positions
/// are machine positions, which name no place after a reset (adrs X8; `specs/3q0n` S7-C23).
const CHANGE_NEEDS_HOME: &str = "Tool change needs a homed machine";

/// The cause of a laser entry on a controller whose restart entry is a spindle's (S4-C12): the pair of the GRBL family only.
const NOT_FOR_LASER: &str = "Not for laser jobs yet";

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

    pub(super) fn plan(&self, job_id: Uuid) -> Option<&Plan> {
        self.plans.iter().find(|p| p.job_id == job_id)
    }

    /// What the entry points of `item` are computed from: its map and change plan if it has them.
    fn source(&self, item: &Item) -> Source<'_> {
        Source {
            map: self.job_maps.get(&item.entry.job_id),
            change: self.change_plans.get(&item.entry.job_id),
            mill: mill(item),
            measured: self.measured_for(item),
            work_retract: self.no_home(),
            reader: self.family.into(),
            change_blocks: self
                .blocks
                .get(&item.entry.job_id)
                .map(|b| b.change_spans())
                .unwrap_or_default(),
        }
    }

    /// The controller says it has no homing (`$22=0`): the position after a reset is the
    /// operator's word, and a mill retracts in work coordinates (adrs X8). Unknown is not this.
    pub(super) fn no_home(&self) -> bool {
        self.homing_on == Some(false)
    }

    /// `$22` as the controller says it. A change of what a machine can do changes the entries it
    /// offers (a machine that cannot home retracts in work coordinates), so the plans are made again.
    pub(super) fn set_homing_on(&mut self, on: Option<bool>) {
        if self.homing_on != on {
            self.homing_on = on;
            if on == Some(false) {
                // Points set before the controller said it cannot home may sit in a frame a reset took.
                self.drop_hand_points();
            }
            self.plan_all();
        }
    }

    /// What the connector knows of the machine now, for the position proof of `item`.
    fn now_of(&self, item: &Item) -> Now {
        Now {
            homed: self.homed,
            machine: self.mpos,
            offset: self.wco,
            unbroken: self.unbroken(item.entry.job_id),
        }
    }

    /// The position of `item` is unproven on a machine that cannot home: the Workpiece step (a
    /// mill) or the reference step (a laser) proves it, by the operator's word (criteria 20, 21).
    pub(super) fn position_unknown(&self, item: &Item) -> bool {
        self.no_home()
            && restart::position(item.entry.stop.as_ref(), &self.now_of(item))
                == Err(restart::NOT_HOMED)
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
        let now = self.now_of(item);
        // On a machine that cannot home the unproven position is the Workpiece step's to clear.
        let position = || {
            restart::position(item.entry.stop.as_ref(), &now)
                .err()
                .map(|cause| match cause {
                    restart::NOT_HOMED if self.no_home() => POSITION_UNKNOWN,
                    other => other,
                })
                .map(str::to_owned)
        };
        // A spindle restart retracts in machine coordinates (`G53`), so the machine must be homed;
        // a Stop-and-same-place proof is enough for a laser only. A machine that cannot home
        // retracts in work coordinates and has nothing to home.
        let homed = || {
            (mill(item) && !self.homed && !self.no_home()).then(|| {
                let row = crate::canonical::row(self.family);
                if row.homed_at_controller {
                    format!("{} is not homed", row.name)
                } else {
                    restart::NOT_HOMED.to_owned()
                }
            })
        };
        state
            .or_else(word)
            .or_else(laser)
            .or_else(position)
            .or_else(homed)
    }

    /// The machine Z a spindle restart retracts to: the job's change plan's safe Z, else
    /// [`TOP_CLEARANCE`] below the top of the Z travel the controller named (the top is 0 for
    /// GRBL's `[-$132, 0]` when it has not).
    pub(super) fn retract_z(&self, job_id: Uuid) -> Millimetres {
        self.change_plans.get(&job_id).map_or_else(
            || {
                let top = self.travel.and_then(|t| t.z).map_or(0.0, |[_, top]| top);
                Millimetres(top - TOP_CLEARANCE.0)
            },
            |plan| plan.safe_z,
        )
    }

    /// `LinuxCNC` names its Z travel from the INI; without it, and without a change plan's safe Z,
    /// the top a retract goes below is unknown (a fixed height could run X and Y into the material).
    fn z_top_unknown(&self, job_id: Uuid) -> bool {
        crate::canonical::row(self.family).names_travel
            && !self.change_plans.contains_key(&job_id)
            && self.travel.and_then(|t| t.z).is_none()
    }

    /// How the spindle restart at `modal` lifts the tool: in work coordinates to the highest Z of
    /// the rapids before the entry on a machine that cannot home, else in machine coordinates
    /// ([`Self::retract_z`]). `None` when such a machine has no rapid to take the height from.
    pub(super) fn retract(&self, job_id: Uuid, modal: &Modal) -> Option<Retract> {
        if self.no_home() {
            return modal.rapid_z.map(|z| Retract::Work(Millimetres(z)));
        }
        // `G53` only on a machine that is homed: the press checked it, this keeps it so.
        (self.homed && !self.z_top_unknown(job_id))
            .then(|| Retract::Machine(self.retract_z(job_id)))
    }

    /// Whether `item` is a laser job on a controller that has no laser restart entry (Smoothieware, Duet).
    fn laser_not_continuable(&self, item: &Item) -> bool {
        item.entry.shape().mode == Some(JobMode::Laser)
            && !crate::canonical::row(self.family).laser_continue
    }

    /// The first cause that refuses a continue of `item` at `line` now; `None` when it would run:
    /// why no point is released, the tool changes, the state, the controller's word, the laser
    /// mode, the position.
    fn restart_cause(&self, plan: &Plan, line: u32, item: &Item) -> Option<String> {
        // First: the list greys Continue job on the row, as it does for any other cause (UX 9.6).
        if self.laser_not_continuable(item) {
            return Some(NOT_FOR_LASER.to_owned());
        }
        let changes = || {
            self.change_plans
                .get(&item.entry.job_id)
                .and_then(|p| p.restart_refusal(line))
                .map(str::to_owned)
        };
        let change_needs_home = || {
            (self.no_home() && self.change_plans.contains_key(&item.entry.job_id))
                .then(|| CHANGE_NEEDS_HOME.to_owned())
        };
        // Both open steps are due after a reset at a change: the Tool step shows first, so Start
        // says "Tool not measured" until the measurement is done (criteria 17, 20).
        let both_due = || {
            plan.stopped_at_change
                && self.tool_cause(item, plan).is_some()
                && self.machine_cause(item).as_deref() == Some(POSITION_UNKNOWN)
        };
        let top_unknown = || {
            (mill(item) && !self.no_home() && self.z_top_unknown(item.entry.job_id))
                .then(|| RETRACT_UNKNOWN.to_owned())
        };
        plan.cause
            .clone()
            .map(|cause| {
                if both_due() {
                    NOT_MEASURED.to_owned()
                } else {
                    cause
                }
            })
            .or_else(change_needs_home)
            .or_else(top_unknown)
            .or_else(changes)
            .or_else(|| self.tool_cause(item, plan))
            .or_else(|| {
                self.other_work_system(item, plan, line)
                    .then(|| "Work offset changed".to_owned())
            })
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
            shown.offset_change = self.offset_change(item).unwrap_or_default();
            if let Some(plan) = self.plan(shown.job_id) {
                shown.restart_line = Some(plan.line);
                // A changed offset is a step of the flow, never a cause (criterion 11); a press
                // without the confirm is still refused (`Machine::workpiece`).
                shown.restart_cause = self.restart_cause(plan, plan.line, item);
                shown.entry_points = plan.shown(self.blocks.get(&plan.job_id).map(|b| &**b));
                shown.tool_need = self.tool_need(item, plan);
                // A mill takes the two reference points too (slice 8, criterion 40); the one
                // point of the laser's first step is the laser's alone.
                shown.references = self.entry_references(item, plan.line).0;
                if !mill(item) {
                    shown.reference = plan.reference_point(plan.line).map(|p| p.map(Millimetres));
                }
                shown.run_offset = item.entry.run_offset.or_else(|| {
                    let stored = item.entry.stop.as_ref()?.work_offset?;
                    Some([stored[0], stored[1]])
                });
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
        self.continue_at(
            job_id,
            (line, proposed == Some(line)),
            &Confirmed::default(),
            peer,
            out,
        );
    }

    /// `ContinueJob { job_id, line }` from `peer`: `line` must be a released point now.
    pub(super) fn continue_job(
        &mut self,
        job_id: Uuid,
        line: u32,
        confirmed: &Confirmed,
        peer: &Peer,
        out: &mut Output,
    ) {
        let released = self
            .plan(job_id)
            .is_some_and(|p| p.point(line).is_some() || (p.points.is_empty() && p.line == line));
        self.continue_at(job_id, (line, released), confirmed, peer, out);
    }

    /// The continue of both messages; `line` is the one asked for and whether it is still offered.
    fn continue_at(
        &mut self,
        job_id: Uuid,
        (line, offered): (u32, bool),
        confirmed: &Confirmed,
        peer: &Peer,
        out: &mut Output,
    ) {
        let Some((kind, mut applied, tool)) =
            self.continue_gate(job_id, (line, offered), confirmed, peer, out)
        else {
            return;
        };
        let Some(mut item) = self.list.remove(job_id) else {
            return;
        };
        // A stop before the line returns this entry; it keeps the confirmed turn then (criterion 33).
        item.entry.turn = applied.turn;
        if peer.role == Role::Owner {
            self.note = None;
        }
        applied.log.tool = tool.log;
        out.list_log.push(ListLog::Continued {
            job_id,
            name: item.entry.name.clone(),
            line,
            kind,
            confirmed: applied.log,
            by: peer.name.clone(),
        });
        let job = Job {
            job_id,
            name: item.entry.name.clone(),
            kind: JobKind::Job,
            dialect: item.entry.dialect,
            mode: item.entry.shape().mode,
            text: std::sync::Arc::clone(&item.text),
        };
        let sent = applied.shifted.map(|(text, map)| Moved {
            map,
            job: Job {
                text,
                ..job.clone()
            },
        });
        self.held = Some(Held {
            job,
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
            run_offset: applied.run_offset,
            turn: applied.turn,
            references: item.entry.references,
            sent,
            length: tool.length,
        });
        self.back = Some(item);
        if self.options.start_rule == StartRule::LocalPress {
            self.waiting = Waiting::Restart;
            self.set(State::AwaitingLocalStart, out);
        } else {
            self.run_restart(out);
        }
    }

    /// Whether the press needs a homed machine and has none: the require-home rule first, then
    /// a change plan's machine positions or a spindle restart's `G53` retract. A machine that
    /// cannot home has no `G53` retract to protect (adrs X8). The error is in `out`.
    fn refuses_home(&self, job_id: Uuid, item: &Item, out: &mut Output) -> bool {
        if self.refuses_unhomed(out) {
            return true;
        }
        let machine_retract = mill(item) && !self.no_home();
        if !self.homed && (self.change_plans.contains_key(&job_id) || machine_retract) {
            let row = crate::canonical::row(self.family);
            if row.homed_at_controller {
                // Curvyo does not home these controllers: the operator does, at the controller.
                Self::error(
                    out,
                    ErrorCode::WrongState,
                    &format!("{} is not homed", row.name),
                );
            } else {
                Self::error(out, ErrorCode::HomeRequired, "Home the machine first");
            }
            return true;
        }
        false
    }

    /// The checks of a continue in the order of the causes: the job, the owner, the line, home,
    /// then the first cause; the kind of the entry when it passes, else the error is in `out`.
    fn continue_gate(
        &mut self,
        job_id: Uuid,
        (line, offered): (u32, bool),
        confirmed: &Confirmed,
        peer: &Peer,
        out: &mut Output,
    ) -> Option<(EntryKind, Applied, ToolRun)> {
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
        // The restart entry of a laser job is the GRBL pair's only (S4-C12, Proposal): the entry
        // written for the others is a spindle's, so a laser job there is refused by name.
        if self.laser_not_continuable(item) {
            Self::error(out, ErrorCode::NotForController, NOT_FOR_LASER);
            return None;
        }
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
        if self.refuses_home(job_id, item, out) {
            return None;
        }
        // The unknown position is no refusal here: `workpiece` takes the owner's confirm of it.
        if let Some(cause) = self
            .restart_cause(plan, line, item)
            .filter(|cause| cause != POSITION_UNKNOWN)
        {
            Self::error(out, ErrorCode::WrongState, &cause);
            return None;
        }
        let tool = match self.tool_run(item, plan, confirmed.measured) {
            Ok(tool) => tool,
            Err(cause) => {
                Self::error(out, ErrorCode::WrongState, &cause);
                return None;
            }
        };
        let applied = match self.workpiece(item, plan, line, confirmed) {
            Ok(applied) => applied,
            Err(cause) => {
                Self::error(out, ErrorCode::WrongState, &cause);
                return None;
            }
        };
        let kind = plan
            .point(line)
            .map_or(EntryKind::Proposed, |(at, _)| EntryKind::at(at));
        Some((kind, applied, tool))
    }
}
