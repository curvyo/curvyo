//! How the job machine takes a submitted job and its chunks: the job becomes current or waits.

use uuid::Uuid;

use super::canonical::Taken;
use super::{BUSY_WORDS, Held, Machine, Output, Waiting};
use crate::assembly::{Assembly, ChunkError, JobShape};
use crate::canonical::Refused;
use crate::machine::People;
use crate::message::{Dialect, ErrorCode, Message, RejectReason, State};

impl Machine {
    pub(super) fn submit(
        &mut self,
        job_id: Uuid,
        name: String,
        shape: JobShape,
        (bytes, sha256): (u64, String),
        sender: &str,
        out: &mut Output,
    ) {
        let refusal = match self.state {
            State::NoController => Some(RejectReason::NoController),
            // Before any byte is assembled (`specs/0159` criterion 95, adrs PL29).
            _ if !self.takes_dialect(shape.dialect) => Some(RejectReason::DialectMismatch),
            _ if shape.dialect == Dialect::Gcode
                && !crate::canonical::row(self.family).takes_either_mode
                && shape.mode != self.speaks.1 =>
            {
                Some(RejectReason::ModeMismatch)
            }
            State::Alarm
            | State::Homing
            | State::Jogging
            | State::Framing
            | State::Focusing
            | State::Pulsing => Some(RejectReason::Busy),
            State::AwaitingLocalStart
                if matches!(
                    self.waiting,
                    Waiting::Home | Waiting::Frame | Waiting::Point
                ) =>
            {
                Some(RejectReason::Busy)
            }
            _ if self.laser_off => Some(RejectReason::LaserModeOff),
            _ if self.laser_unknown => Some(RejectReason::LaserModeUnknown),
            _ => None,
        };
        if let Some(reason) = refusal {
            let refused = Refused {
                reason,
                detail: None,
            };
            Self::reject_with(out, job_id, self.mode_words(refused));
        } else if self.knows(job_id) || self.seen.contains(&job_id) {
            // The same id twice is no second job, also once the first one arrived and ended.
            Self::reject(out, job_id, RejectReason::Busy);
        } else if !self.becomes_current() {
            self.submit_waiting((job_id, name, shape), (bytes, sha256), sender, out);
        } else if self
            .word
            .as_deref()
            .is_some_and(|w| BUSY_WORDS.contains(&w))
        {
            Self::reject(out, job_id, RejectReason::Busy);
        } else {
            let tools = std::mem::take(&mut self.announced_tools);
            match Assembly::begin(job_id, name, shape, bytes, sha256) {
                Err(reason) => Self::reject(out, job_id, reason),
                Ok(assembly) => {
                    let assembly = assembly.with_tools(tools);
                    sender.clone_into(&mut self.sender);
                    self.held = None;
                    self.set(State::Receiving, out);
                    if assembly.is_full() {
                        self.complete(assembly, out);
                    } else {
                        self.assembly = Some(assembly);
                    }
                }
            }
        }
    }

    pub(super) fn chunk(&mut self, job_id: Uuid, index: u32, text: &str, out: &mut Output) {
        if self.chunk_frame(job_id, index, text, out) {
            return;
        }
        let current = self.assembly.as_ref().is_some_and(|a| a.job_id() == job_id);
        if !current {
            if !self.chunk_waiting(job_id, index, text, out) {
                Self::error(out, ErrorCode::UnknownJob, "No job with this id is held.");
            }
            return;
        }
        let Some(assembly) = self.assembly.as_mut() else {
            return;
        };
        match assembly.push(job_id, index, text) {
            Ok(()) if assembly.is_full() => {
                if let Some(assembly) = self.assembly.take() {
                    self.complete(assembly, out);
                }
            }
            Ok(()) => {}
            Err(ChunkError::UnknownJob) => {
                Self::error(out, ErrorCode::UnknownJob, "No job with this id is held.");
            }
            Err(ChunkError::Reject(reason)) => {
                let held_id = assembly.job_id();
                self.assembly = None;
                Self::reject(out, held_id, reason);
                self.set(State::Idle, out);
            }
        }
    }

    fn complete(&mut self, mut assembly: Assembly, out: &mut Output) {
        let job_id = assembly.job_id();
        let announced = assembly.sha256().to_owned();
        let tools = assembly.take_tools();
        let taken = assembly
            .finish()
            .map_err(|reason| Refused {
                reason,
                detail: None,
            })
            .and_then(|job| self.take(job, announced, &tools));
        match taken {
            Ok(Taken {
                job,
                sha256,
                warnings,
            }) => {
                self.remember(job_id);
                let lines = job.commands();
                self.held = Some(Held {
                    job,
                    sha256,
                    lines,
                    line: 0,
                    elapsed_ms: 0,
                    people: People {
                        sent_by: std::mem::take(&mut self.sender),
                        started_by: None,
                        confirmed_by: None,
                    },
                    from_line: None,
                    run_offset: None,
                    turn: None,
                    references: Default::default(),
                    sent: None,
                    length: None,
                });
                out.messages.push(Message::JobAccepted {
                    job_id,
                    position: None,
                    warnings,
                });
                self.set(State::Ready, out);
            }
            Err(refusal) => {
                Self::reject_with(out, job_id, refusal);
                self.set(State::Idle, out);
            }
        }
    }
}

impl Machine {
    /// Records `job_id` as announced, dropping the oldest beyond [`super::SEEN_JOBS`].
    pub(super) fn remember(&mut self, job_id: Uuid) {
        if self.seen.len() >= super::SEEN_JOBS {
            self.seen.pop_front();
        }
        self.seen.push_back(job_id);
    }
}
