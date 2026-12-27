//! The end of a Duet run: the idle after `processing`, the conclusion of a job and the Stop path
//! (`specs/bkdk` S3j-C12, ADR fmbs decisions 5 and 6).

use std::time::Duration;

use curvyo_connector_core::Event;

use super::{Held, LOST, Phase, Run, Then, response};
use crate::duet::http::{Req, Response};

impl Run {
    pub(super) fn ending(
        &mut self,
        req: &Req,
        response: &Response,
        at: Duration,
        events: &mut Vec<Event>,
    ) {
        let Phase::Ending(job, reply) = self.phase.clone() else {
            return;
        };
        let (mut job, mut reply) = (job, reply);
        match req {
            Req::Reply => {
                reply = true;
                if let Some(text) = response::error_in(&response.body) {
                    self.error.get_or_insert(text);
                }
            }
            Req::Model("job") => match response::job(response) {
                Ok(facts) => job = Some(facts),
                Err(f) => return self.interrupted(f.words(), at, events),
            },
            _ => {}
        }
        self.phase = Phase::Ending(job, reply);
        self.conclude(at, events);
    }

    /// The end of the file: Done, or why it is not.
    pub(super) fn conclude(&mut self, at: Duration, events: &mut Vec<Event>) {
        let Phase::Ending(Some(job), true) = &self.phase else {
            return;
        };
        let elapsed_ms = self.elapsed_ms(at);
        let fine = job.last_name.as_deref() == Some(self.file) && !job.aborted && !job.cancelled;
        let (error, ended_early) = (self.error.clone(), !fine);
        if let Some(text) = error {
            self.interrupted(&text, at, events);
        } else if ended_early {
            self.interrupted("The Duet ended the job early", at, events);
        } else {
            self.over(events, Event::JobFinished { elapsed_ms });
        }
    }

    pub(super) fn stopping(
        &mut self,
        req: &Req,
        response: &Response,
        at: Duration,
        events: &mut Vec<Event>,
    ) {
        let Phase::Stopping(m0, deadline, then) = self.phase.clone() else {
            return;
        };
        match req {
            Req::Model("state.status") => match response::status(response) {
                Ok(word) if word == "idle" => {
                    let elapsed_ms = self.elapsed_ms(at);
                    match then {
                        Then::Stopped => self.over(events, Event::Stopped),
                        Then::Interrupted(detail) => {
                            self.over(events, Event::JobInterrupted { elapsed_ms, detail });
                        }
                    }
                }
                Ok(word) if word == "paused" && !m0 => {
                    self.phase = Phase::Stopping(true, deadline, then);
                    self.queue.push_back(Req::Gcode("M0".to_owned()));
                }
                Ok(word) if word == "processing" && !m0 => {
                    self.queue.push_back(Req::Gcode("M25".to_owned()));
                }
                _ => {}
            },
            Req::Reply => {
                if let Some(text) = response::error_in(&response.body) {
                    self.error.get_or_insert(text);
                }
            }
            _ => {}
        }
    }

    /// The clock: a start that did not start, a board that stopped answering, a Stop that did not end.
    pub(in crate::duet) fn tick(&mut self, at: Duration) -> Vec<Event> {
        let mut events = Vec::new();
        match self.phase.clone() {
            Phase::Starting(deadline) if at > deadline => {
                self.refuse("The Duet did not start the file", &mut events);
            }
            Phase::Stopping(_, deadline, then) if at > deadline => match then {
                Then::Stopped => self.over(&mut events, Event::StopUnconfirmed),
                Then::Interrupted(_) => self.interrupted("The Duet did not stop", at, &mut events),
            },
            Phase::Running | Phase::Ending(..) | Phase::Stopping(..)
                if at.saturating_sub(self.last_model) > LOST =>
            {
                self.interrupted("Lost the link to the Duet", at, &mut events);
            }
            _ => {}
        }
        events
    }

    /// Pause: `M25`; the job shows Paused when the board says `paused`.
    pub(in crate::duet) fn pause(&mut self) -> Vec<Event> {
        if matches!(
            self.phase,
            Phase::Gate | Phase::Upload | Phase::Verify | Phase::Start | Phase::Starting(_)
        ) && !self.pause_early
        {
            self.pause_early = true;
            return vec![Event::PauseDraining];
        }
        if self.phase == Phase::Running && self.held == Held::No && !self.pause_asked {
            self.pause_asked = true;
            self.queue.push_back(Req::Gcode("M25".to_owned()));
            return vec![Event::PauseDraining];
        }
        Vec::new()
    }

    /// Resume: `M24` when paused or pausing; the job shows Resumed when the board took it.
    pub(in crate::duet) fn resume(&mut self) {
        self.pause_early = false;
        if self.phase == Phase::Running && (self.held != Held::No || self.pause_asked) {
            self.pause_asked = false;
            self.queue.push_back(Req::Gcode("M24".to_owned()));
        }
    }

    /// Stop: before `M32` nothing runs, so nothing is sent; after it `M25`, then `M0`.
    pub(in crate::duet) fn stop(&mut self, at: Duration) -> Vec<Event> {
        let mut events = Vec::new();
        match self.phase {
            Phase::Gate | Phase::Upload | Phase::Verify => {
                self.over(&mut events, Event::StoppedBeforeStart);
            }
            Phase::Over | Phase::Stopping(..) => {}
            _ => self.stop_with(Then::Stopped, at),
        }
        events
    }
}
