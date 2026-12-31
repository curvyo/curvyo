//! The connector's own stop of the running jobs or go to points before it exits or resets: all
//! machines at once, with one limit for all.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use curvyo_connector_core::{ErrorCode, JobResult, State};

use super::{Connector, locked};
use crate::admin_log::AdminEvent;
use crate::hub::{Hub, Refused};
use crate::state_dir::{self, StateDirError};

/// The longest a stop at exit may take: G12's hold and banner limits plus `M5` and `M9`.
const EXIT_STOP: Duration = Duration::from_secs(6);

/// The jobs a first termination signal lets finish.
pub struct Finishing(Vec<(Arc<Hub>, String)>);

impl Finishing {
    /// How each ended: `long.gcode completed`, joined by commas.
    #[must_use]
    pub fn ends(&self) -> String {
        let ends: Vec<String> = self
            .0
            .iter()
            .map(|(hub, name)| format!("{name} {}", end_word(hub.state())))
            .collect();
        ends.join(", ")
    }
}

/// The end word of a job that just ended.
fn end_word(state: State) -> &'static str {
    match state {
        State::Done {
            result: JobResult::Completed,
        } => "completed",
        State::Done {
            result: JobResult::Stopped,
        } => "stopped",
        State::Done {
            result: JobResult::Failed,
        } => "failed",
        _ => "ended",
    }
}

impl Connector {
    /// `Shutdown { stop_running }`: refused with `WrongState` while [`Connector::stop_for_exit`]
    /// would stop something and the owner did not agree to it.
    ///
    /// # Errors
    /// `WrongState`; nothing changes.
    pub fn check_shutdown(&self, stop_running: bool) -> Result<(), Refused> {
        if stop_running {
            return Ok(());
        }
        let busy: Vec<String> = self
            .hubs()
            .iter()
            .filter(|h| h.exit_would_stop())
            .map(|h| h.name())
            .collect();
        if busy.is_empty() {
            return Ok(());
        }
        Err(Refused {
            code: ErrorCode::WrongState,
            text: format!(
                "A job is running{}; shut down with stop_running to stop it first.",
                self.on_machines(&busy)
            ),
        })
    }

    /// Writes the `shutdown` line of `admin.log`, by the owner who asked.
    pub fn log_shutdown(&self, by: &str) {
        self.common.append_admin(by, &AdminEvent::Shutdown);
    }

    /// A first termination signal (`specs/yccg-cloud` criterion 124 a): from now on no machine
    /// starts anything; the jobs that run or are paused go on, and the caller exits when
    /// [`Connector::exit_would_stop`] turns false. `None` without a job: the caller exits at once.
    #[must_use]
    pub fn exit_after_job(&self) -> Option<Finishing> {
        self.close_for_starts().keep();
        let jobs: Vec<_> = self
            .hubs()
            .iter()
            .filter_map(|h| Some((Arc::clone(h), h.exit_after_job()?)))
            .collect();
        (!jobs.is_empty()).then_some(Finishing(jobs))
    }

    /// Whether [`Connector::stop_for_exit`] would stop a job or a go to point now.
    #[must_use]
    pub fn exit_would_stop(&self) -> bool {
        self.hubs().iter().any(|h| h.exit_would_stop())
    }

    /// Stops what runs on every machine, for the operator's signal or, with `owner`, for the
    /// owner whose `Shutdown` or `Reset` it is: the names, joined by commas.
    pub fn stop_for_exit(&self, now: Instant, owner: Option<&str>) -> Option<String> {
        self.close_for_starts().keep();
        let stopped: Vec<String> = self
            .hubs()
            .iter()
            .filter_map(|h| match owner {
                Some(by) => h.stop_for_owner_exit(now, by),
                None => h.stop_for_exit(now),
            })
            .collect();
        (!stopped.is_empty()).then(|| stopped.join(", "))
    }

    /// After [`Connector::stop_for_exit`] named something: waits until every controller confirmed
    /// its stop, at most G12's limits for all together, so its reset goes out before the port
    /// closes.
    pub fn await_exit_stop(&self) {
        let until = Instant::now() + EXIT_STOP;
        while self.hubs().iter().any(|h| h.is_stopping()) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Empties the state directory once a change of the configuration that is on its way is
    /// through; none is taken after it, although a connection's thread may still ask.
    pub(crate) fn wipe(&self) -> Result<(), StateDirError> {
        let _one_at_a_time = locked(&self.common.change);
        self.common.wiped.store(true, Ordering::Relaxed);
        self.freeze_stores();
        state_dir::empty(&self.common.state_dir)
    }

    /// Before a wipe: everything queued for the job stores is on disk and nothing is written
    /// after it, so the deletion is the last word on the directory.
    fn freeze_stores(&self) {
        for hub in self.hubs() {
            hub.freeze_store();
        }
    }
}
