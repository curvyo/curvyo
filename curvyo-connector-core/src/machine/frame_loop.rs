//! How a looped frame lives on between laps: its lease, its replacement at the lap end and its
//! end after the lap that runs (ADR zc4t decisions 1, 3 and 5).
//!
//! Only the loop's own sender keeps, ends or replaces it; a late keep-alive or the close of its
//! connection is the frame stop of `frame.rs`, which never waits for the lap. The lease holds
//! until the stream ends, through the last lap after `FrameLoopEnd` too (`specs/0140` adrs P2).

use std::time::Duration;

use uuid::Uuid;

use super::{ControllerCommand, Machine, Output, Peer};
use crate::MAX_CHUNK_BYTES;
use crate::assembly::{Assembly, ChunkError, Job, JobShape};
use crate::message::{ErrorCode, JobKind, Message, RejectReason, State};

/// How long a looped frame runs without a `FrameKeep` (ADR zc4t decision 3); the app keeps it
/// alive every 250 ms.
pub const FRAME_LOOP_LEASE: Duration = Duration::from_secs(1);

/// The loop of a looped frame, beside its run.
#[derive(Debug, Clone)]
pub(super) struct FrameLoop {
    /// The id the loop started with: `FrameKeep`, `FrameLoopEnd` and `replaces` may name it or
    /// the frame that runs.
    first: Uuid,
    /// When the loop stops without a keep-alive; `None` until the first clock while it runs.
    deadline: Option<Duration>,
    /// The replacement that is still arriving.
    incoming: Option<Assembly>,
    /// The newest checked replacement, for the next lap end.
    next: Option<Job>,
    /// The frame of the lap before a replacement, until the controller took the replacement.
    prior: Option<Job>,
    /// `FrameLoopEnd` was taken: the lap that runs is the last, under the lease still.
    ending: bool,
}

impl FrameLoop {
    /// The loop of the frame `first`.
    pub(super) fn new(first: Uuid) -> Self {
        Self {
            first,
            deadline: None,
            incoming: None,
            next: None,
            prior: None,
            ending: false,
        }
    }

    /// A powered frame that runs once: under the lease from the start, with no lap after it.
    pub(super) fn once(first: Uuid) -> Self {
        Self {
            ending: true,
            ..Self::new(first)
        }
    }

    /// Whether the controller laps the frame (a loop not yet released).
    pub(super) fn laps(&self) -> bool {
        !self.ending
    }

    fn names(&self, running: Uuid, job_id: Uuid) -> bool {
        job_id == running || job_id == self.first
    }
}

impl Machine {
    /// The first id of the looped frame in the slot, arriving, waiting or running, its last
    /// lap too; `None` without a loop.
    #[must_use]
    pub fn frame_loop_id(&self) -> Option<Uuid> {
        self.frame
            .as_ref()
            .and_then(|f| f.looped.as_ref())
            .map(|lp| lp.first)
    }

    /// The loop that runs or waits and was sent by `peer` under `job_id`; the error sentence
    /// when there is none, or when it is another sender's.
    fn own_loop(&mut self, job_id: Uuid, peer: &Peer) -> Result<&mut FrameLoop, &'static str> {
        let Some(run) = self.frame.as_mut().filter(|f| f.job.is_some()) else {
            return Err("No looped frame runs.");
        };
        let running = run.job_id;
        if run.peer != *peer {
            return Err("Another client holds the frame.");
        }
        match run.looped.as_mut() {
            Some(lp) if lp.names(running, job_id) => Ok(lp),
            _ => Err("No looped frame runs."),
        }
    }

    /// `FrameKeep`: the lease starts again from now; from anyone but the sender it changes
    /// nothing.
    pub(super) fn frame_keep(&mut self, job_id: Uuid, peer: &Peer, out: &mut Output) {
        let now = self.now;
        let framing = self.state == State::Framing;
        match self.own_loop(job_id, peer) {
            Ok(lp) if framing => lp.deadline = Some(now + FRAME_LOOP_LEASE),
            Ok(_) => {}
            Err(sentence) => Self::error(out, ErrorCode::WrongState, sentence),
        }
    }

    /// `FrameLoopEnd`: the lap that runs is the last, then the stream ends; the lease holds
    /// until then. A loop that still waits for its confirmation is discarded.
    pub(super) fn frame_loop_end(&mut self, job_id: Uuid, peer: &Peer, out: &mut Output) {
        match self.own_loop(job_id, peer) {
            Ok(lp) => {
                lp.ending = true;
                lp.incoming = None;
                lp.next = None;
            }
            Err(sentence) => {
                Self::error(out, ErrorCode::WrongState, sentence);
                return;
            }
        }
        if self.state != State::Framing {
            self.end_frame(None, out);
        }
    }

    /// The loop's connection closed: the frame stop while it runs (its last lap too), the
    /// waiting loop discarded.
    pub(super) fn frame_loop_gone(&mut self, out: &mut Output) {
        if self.frame_loop_id().is_none() {
            return;
        }
        if self.state == State::Framing {
            self.stop_frame(out);
        } else {
            self.end_frame(None, out);
        }
    }

    /// The clock while a loop runs: the lease starts at the first tick, a late keep-alive is
    /// the frame stop, in the last lap too.
    pub(super) fn frame_loop_clock(&mut self, now: Duration, out: &mut Output) {
        if self.state != State::Framing || self.stop_pending {
            return;
        }
        let Some(lp) = self.frame.as_mut().and_then(|f| f.looped.as_mut()) else {
            return;
        };
        match lp.deadline {
            None => lp.deadline = Some(now + FRAME_LOOP_LEASE),
            Some(deadline) if now >= deadline => self.stop_frame(out),
            Some(_) => {}
        }
    }

    /// `SubmitJob` of a frame that `replaces` the running loop: taken only from the loop's
    /// sender while it runs, else `Busy`; the newest replacement wins at the lap end.
    pub(super) fn submit_replacement(
        &mut self,
        (job_id, name): (Uuid, String),
        (bytes, sha256): (u64, String),
        (peer, replaces): (&Peer, Uuid),
        out: &mut Output,
    ) {
        let known = self.knows(job_id);
        let framing = self.state == State::Framing && !self.stop_pending;
        let refusal = if bytes > MAX_CHUNK_BYTES as u64 {
            Some(RejectReason::TooLarge)
        } else if known || !framing || self.own_loop(replaces, peer).map_or(true, |lp| lp.ending) {
            Some(RejectReason::Busy)
        } else {
            None
        };
        if let Some(reason) = refusal {
            Self::reject(out, job_id, reason);
            return;
        }
        match Assembly::begin(job_id, name, JobShape::laser(JobKind::Frame), bytes, sha256) {
            Err(reason) => Self::reject(out, job_id, reason),
            Ok(assembly) if assembly.is_full() => self.complete_replacement(assembly, out),
            Ok(assembly) => {
                let now = self.now;
                if let Ok(lp) = self.own_loop(replaces, peer) {
                    lp.incoming = Some(assembly);
                    lp.deadline = Some(now + FRAME_LOOP_LEASE);
                }
            }
        }
    }

    /// A chunk of the replacement that arrives; false when none arrives under `job_id`. Each
    /// chunk renews the lease: a long replacement holds the app's keep-alives back.
    pub(super) fn chunk_replacement(
        &mut self,
        job_id: Uuid,
        index: u32,
        text: &str,
        out: &mut Output,
    ) -> bool {
        let Some(lp) = self.frame.as_mut().and_then(|f| f.looped.as_mut()) else {
            return false;
        };
        let Some(assembly) = lp.incoming.as_mut().filter(|a| a.job_id() == job_id) else {
            return false;
        };
        lp.deadline = Some(self.now + FRAME_LOOP_LEASE);
        match assembly.push(job_id, index, text) {
            Ok(()) if assembly.is_full() => {
                if let Some(assembly) = lp.incoming.take() {
                    self.complete_replacement(assembly, out);
                }
            }
            Ok(()) => {}
            Err(ChunkError::UnknownJob) => {
                Self::error(out, ErrorCode::UnknownJob, "No job with this id is held.");
            }
            Err(ChunkError::Reject(reason)) => {
                lp.incoming = None;
                Self::reject(out, job_id, reason);
            }
        }
        true
    }

    /// The replacement is whole: the words of a frame, then it waits for the lap end; the loop
    /// keeps its frame when the replacement is refused. A replacement keeps the lease too.
    fn complete_replacement(&mut self, assembly: Assembly, out: &mut Output) {
        let job_id = assembly.job_id();
        let job = match assembly.finish() {
            Ok(job) => job,
            Err(reason) => return Self::reject(out, job_id, reason),
        };
        if let Err(reason) = self.checked_frame(&job.text) {
            return Self::reject(out, job_id, reason);
        }
        let now = self.now;
        let Some(lp) = self.frame.as_mut().and_then(|f| f.looped.as_mut()) else {
            return Self::reject(out, job_id, RejectReason::Busy);
        };
        lp.next = Some(job);
        lp.deadline = Some(now + FRAME_LOOP_LEASE);
        out.messages.push(Message::JobAccepted {
            warnings: Vec::new(),
            job_id,
            position: None,
        });
    }

    /// The controller wrote a lap's last line: the next lap is the newest replacement or the
    /// same frame; after `FrameLoopEnd` or a stop there is none, and the stream ends.
    pub(super) fn lap_written(&mut self, out: &mut Output) {
        if self.stop_pending {
            return;
        }
        let Some(run) = self.frame.as_mut() else {
            return;
        };
        let Some(lp) = run.looped.as_mut().filter(|lp| !lp.ending) else {
            return;
        };
        lp.prior = None;
        let swapped = lp.next.take().map(|next| {
            let id = next.job_id;
            lp.prior = run.job.replace(next);
            id
        });
        if let Some(id) = swapped {
            run.job_id = id;
        }
        let job_id = run.job_id;
        out.commands.push(ControllerCommand::FrameLap { job_id });
        if swapped.is_some() {
            self.detail = None;
            out.messages.push(self.status());
        }
    }

    /// The controller refused the replacement's lap and repeats the last good one: the loop
    /// keeps that frame and names the cause while it stays `Framing`.
    pub(super) fn lap_refused(&mut self, detail: String, out: &mut Output) {
        let Some(run) = self.frame.as_mut() else {
            return;
        };
        if let Some(prior) = run.looped.as_mut().and_then(|lp| lp.prior.take()) {
            run.job_id = prior.job_id;
            run.job = Some(prior);
        }
        self.detail = Some(detail);
        out.messages.push(self.status());
    }
}
