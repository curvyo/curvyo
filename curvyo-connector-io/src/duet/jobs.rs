//! How the Duet controller runs a job (`specs/bkdk` S3j-C10 to C13): it starts the run of
//! `run.rs`, hands the client one request at a time (the run's, a Stop's, or the axes' own poll),
//! and routes each answer to whoever asked.

use std::time::Duration;

use curvyo_connector_core::canonical::{CanonicalFacts, Family};
use curvyo_connector_core::{Event, Job, Millimetres};

use super::client::Got;
use super::http::Req;
use super::run::Run;
use super::{DuetController, Owner, response};

/// The words of a settings write asked while a job runs.
pub(super) const BUSY_JOB: &str = "Duet is busy with a job";
/// The moves the Duet holds ahead of the one it runs: `RepRapFirmware`'s DDA ring (20 on 32-bit
/// boards, unverified against real firmware). A wider reach would put the proposed line before
/// the first move of a job stopped early, which no entry can rebuild (S3j-C13).
const PLANNER_BLOCKS: u32 = 20;
/// How often the axes are asked while no job runs.
const AXES_EVERY: Duration = Duration::from_secs(2);
/// The words of a start with no link.
const LINK_LOST: &str = "Lost the link to the Duet";

impl DuetController {
    /// A run begins at `at` for `job`, whole or from `from` with the entry lines first.
    pub(super) fn begin(
        &mut self,
        job: Option<&Job>,
        from: Option<(u32, &[String])>,
        at: Duration,
    ) -> Vec<Event> {
        let refuse = |text: &str| {
            vec![Event::StartRefused {
                text: text.to_owned(),
            }]
        };
        if self.run.is_some() {
            return Vec::new();
        }
        let Some(job) = job else {
            return refuse("No job to run");
        };
        if !self.link_up {
            return refuse(LINK_LOST);
        }
        self.run = Some(Run::begin(&job.text, from, at));
        Vec::new()
    }

    pub(super) fn with_run(&mut self, turn: impl FnOnce(&mut Run) -> Vec<Event>) -> Vec<Event> {
        let events = self.run.as_mut().map(turn).unwrap_or_default();
        self.drop_over_run();
        events
    }

    fn drop_over_run(&mut self) {
        if self.run.as_ref().is_some_and(Run::is_over) {
            self.run = None;
        }
    }

    /// Stop: the run's `M25` and `M0`, or `M112` for a program of somebody else (S10c-C8).
    pub(super) fn stop(&mut self, at: Duration) -> Vec<Event> {
        if self.run.is_some() {
            return self.with_run(|run| run.stop(at));
        }
        if self.link_up {
            self.stop_pending += 1;
            if self.owner == Some(Owner::Facts)
                && self
                    .client
                    .replace_while_connecting(Req::Gcode("M112".to_owned()))
            {
                self.stop_pending -= 1;
                self.owner = Some(Owner::Stop);
            }
        }
        Vec::new()
    }

    /// One turn: the answer read, the clock, and the next request.
    pub(super) fn turn(&mut self, read: &[u8], at: Duration) -> Vec<Event> {
        let mut events = Vec::new();
        if let Some(got) = self.client.feed(read, at) {
            events.extend(self.route(got, at));
        }
        if let Some(got) = self.client.tick(at) {
            events.extend(self.route(got, at));
        }
        if let Some(run) = self.run.as_mut() {
            events.extend(run.tick(at));
            self.drop_over_run();
        }
        if !self.client.busy() && self.link_up {
            self.pump(at);
        }
        events
    }

    /// The next request, by priority: a Stop, the run's, the axes' poll.
    fn pump(&mut self, at: Duration) {
        if self.stop_pending > 0 {
            self.stop_pending -= 1;
            self.owner = Some(Owner::Stop);
            self.client.send(Req::Gcode("M112".to_owned()), at);
        } else if let Some(run) = self.run.as_mut() {
            if let Some(req) = run.next(at) {
                self.owner = Some(Owner::Run);
                self.client.send(req, at);
            }
        } else if at >= self.next_axes {
            self.next_axes = at + AXES_EVERY;
            self.owner = Some(Owner::Facts);
            self.client.send(Req::Model("move.axes"), at);
        }
    }

    /// An answer or a failure goes to the owner of the request.
    pub(super) fn route(&mut self, got: Got, at: Duration) -> Vec<Event> {
        let owner = self.owner.take();
        let events = match (owner, got) {
            // The head's place is asked among the run's polls, and told as the idle poll's.
            (Some(Owner::Run), Got::Answer(Req::Model("move.axes"), response)) => {
                self.axes_events(&response)
            }
            (Some(Owner::Run), Got::Answer(req, response)) => self
                .run
                .as_mut()
                .map(|run| run.answer(&req, &response, at))
                .unwrap_or_default(),
            (Some(Owner::Run), Got::Failed(req, fail)) => self
                .run
                .as_mut()
                .map(|run| run.failed(&req, fail, at))
                .unwrap_or_default(),
            (Some(Owner::Facts), Got::Answer(_, response)) => self.axes_events(&response),
            _ => Vec::new(),
        };
        self.drop_over_run();
        events
    }

    /// What `move.axes` adds: the homed level and the Z top a continue retracts to.
    fn axes_events(&mut self, answer: &super::http::Response) -> Vec<Event> {
        let Ok(axes) = response::axes(answer) else {
            return Vec::new();
        };
        let mut events = Vec::new();
        if self.homed != Some(axes.homed) {
            self.homed = Some(axes.homed);
            events.push(if axes.homed {
                Event::Homed
            } else {
                Event::NotHomed
            });
        }
        if let Some((machine, user)) = axes.position
            && self.position != axes.position
        {
            self.position = axes.position;
            let offset = [0, 1, 2].map(|i| Millimetres(machine[i].0 - user[i].0));
            events.push(Event::MachinePosition {
                machine: Some(machine),
                offset: Some(offset),
            });
            events.push(Event::Position(user));
        }
        if self.travel != axes.travel {
            self.travel = axes.travel;
            events.push(Event::Travel(axes.travel));
        }
        events
    }

    /// What the controller tells the job machine when its link opens the first time: its family
    /// (a canonical job is translated for it) and its planner; the homed level follows from
    /// `move.axes`.
    pub(super) fn facts_at_link_up(&mut self) -> Vec<Event> {
        self.next_axes = self.now;
        if std::mem::replace(&mut self.told_facts, true) {
            return Vec::new();
        }
        vec![
            Event::ControllerFacts(CanonicalFacts {
                family: Family::Duet,
                s_max: None,
            }),
            Event::Planner {
                blocks: PLANNER_BLOCKS,
            },
        ]
    }
}
