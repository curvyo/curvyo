//! The stop of a running job or a go to point on this machine before the connector exits or
//! resets.

use std::time::Instant;

use curvyo_connector_core::{Event, InterruptCause, Message, Peer, Role, State};

use super::{Hub, Inner};

/// Whether the connector would stop something to exit: a running or paused job (a paused job
/// whose resume waits counts) or a go to point. One source of truth for [`Hub::stop_for_exit`]
/// and the refusal of a `Shutdown` that did not agree to it (ADR 0107 decision 9).
fn would_stop(inner: &Inner) -> bool {
    inner.machine.waits_for_resume()
        || matches!(
            inner.machine.state(),
            State::Running | State::Paused | State::Focusing | State::Pulsing
        )
}

impl Hub {
    /// A first termination signal (`specs/yccg-cloud` criterion 124 a): with a job running or
    /// paused, the job machine refuses new jobs and starts and skips run next, the status says
    /// so, the terminal gets "Exit requested: ..."; the job's name is returned
    /// and the caller exits when [`Hub::exit_would_stop`] turns false. A go to point or no job:
    /// `None`, the caller exits at once (a go to point is stopped by [`Hub::stop_for_exit`]).
    pub fn exit_after_job(&self) -> Option<String> {
        let mut inner = self.lock();
        let job = inner.machine.waits_for_resume()
            || matches!(inner.machine.state(), State::Running | State::Paused);
        if !job {
            return None;
        }
        let out = inner.machine.exit_after_job();
        let name = inner.job_name.clone();
        for message in out.messages {
            self.route(&mut inner, message, &mut Vec::new());
        }
        let _ = inner.notices.send(format!(
            "Exit requested: finishing {name} first; send the signal again to stop it now"
        ));
        Some(name)
    }

    /// Whether [`Hub::stop_for_exit`] would stop a job or a go to point now.
    #[must_use]
    pub fn exit_would_stop(&self) -> bool {
        would_stop(&self.lock())
    }

    /// Stops a running or paused job as a client's Stop would (G16, A19) for the operator's
    /// second termination signal: the job is written interrupted by the signal at its line
    /// (`specs/yccg-cloud` criterion 119). The job's name if one ran, "Focus point" for a go to
    /// point. A paused job whose resume waits for an owner counts as paused.
    pub fn stop_for_exit(&self, now: Instant) -> Option<String> {
        self.stop_for_exit_by(now, None)
    }

    /// [`Hub::stop_for_exit`] for the owner `by` whose `Shutdown` agreed to stop the job or whose
    /// `Reset` stops it: a stop by that owner, not a signal.
    pub fn stop_for_owner_exit(&self, now: Instant, by: &str) -> Option<String> {
        self.stop_for_exit_by(now, Some(by))
    }

    fn stop_for_exit_by(&self, now: Instant, owner: Option<&str>) -> Option<String> {
        let mut inner = self.lock();
        if !would_stop(&inner) {
            return None;
        }
        if matches!(inner.machine.state(), State::Focusing | State::Pulsing) {
            // A go to point ends with the connector: the move by the jog cancel, the pulse by the
            // stop of G12 before the port closes (`specs/0118` 35 c).
            let stop = Event::Message(Message::Stop, Peer::host());
            self.apply(&mut inner, stop, now, &mut Vec::new());
            return Some("Focus point".to_owned());
        }
        let name = inner.job_name.clone();
        let stopper = owner.map_or_else(Peer::host, |by| Peer::new(by, Role::Owner));
        if owner.is_none() {
            inner.machine.mark_exit_stop(InterruptCause::Signal);
        }
        // The job is written as interrupted at its line, then the list stays as it is.
        let at = self.at(now);
        inner.sync_store(at, true);
        // The job time so far: the Stop's count after the freeze would not be written.
        inner.service_flush(at);
        inner.store.flush();
        inner.frozen = true;
        self.apply(
            &mut inner,
            Event::Message(Message::Stop, stopper),
            now,
            &mut Vec::new(),
        );
        Some(name)
    }

    /// Whether a stop is still on its way to the controller, or something runs on.
    pub(crate) fn is_stopping(&self) -> bool {
        matches!(
            self.state(),
            State::Running | State::Paused | State::Focusing | State::Pulsing
        )
    }
}
