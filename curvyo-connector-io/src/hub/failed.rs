//! "Controller failed" (`specs/0177` MM8, criterion 11): a panic of controller code ends at the
//! hub, the controller is dropped and built again after a growing wait.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use curvyo_connector_core::{ControllerCommand, Event, Job, LogLevel, PointKey, Restarts};

use super::link::controller_of;
use super::{ControllerChoice, Hub, Inner};
use crate::controller::Controller;
use crate::grbl::controller::SAFETY;

/// The words of `Status.detail` while the controller is down after a panic.
const DETAIL: &str = "Controller failed";

/// Smoothieware's console stop.
const CTRL_X: &[u8] = b"\x18";

/// What the hub keeps to stop a failed controller and to try it again.
pub(super) struct Failure {
    /// The controller the machine has now.
    pub(super) choice: ControllerChoice,
    /// The waits between tries: 1, 2, 4 up to 60 s.
    restarts: Restarts,
    /// Set from the panic until the next try.
    pub(super) down: bool,
    /// A command panicked inside `apply`; handled when its queue is through.
    pub(super) panicked: bool,
    /// The stop bytes the link thread writes before it closes its port.
    pub(super) close: Option<Vec<u8>>,
}

impl Failure {
    pub(super) fn new(choice: ControllerChoice) -> Self {
        Self {
            choice,
            restarts: Restarts::default(),
            down: false,
            panicked: false,
            close: None,
        }
    }

    /// A new configuration's controller: nothing of the old one's failure holds.
    pub(super) fn replace(&mut self, choice: ControllerChoice) {
        *self = Self::new(choice);
    }

    /// Hands `command` to the controller. One that panics is dropped at once, so nothing more is
    /// asked of it, and [`Hub::controller_failed`] follows when the queue of events is through.
    /// Its bytes go out with the next turn of the serial thread.
    pub(super) fn command(
        &mut self,
        slot: &mut Option<Box<dyn Controller>>,
        locked_points: Vec<PointKey>,
        command: &ControllerCommand,
        job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event> {
        let Some(controller) = slot.as_mut() else {
            return Vec::new();
        };
        let events = guarded(|| {
            controller.set_locked_points(locked_points);
            controller.command(command, job, at)
        });
        events.unwrap_or_else(|| {
            let failed = slot.take();
            let _ = guarded(move || drop(failed));
            self.panicked = true;
            Vec::new()
        })
    }
}

/// `f`, or `None` when it panicked. No profile may set `panic = "abort"`.
pub(crate) fn guarded<T>(f: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(f)).ok()
}

/// What stops a machine whose controller is gone, where that needs no answer: GRBL's reset with
/// spindle and coolant off, Smoothieware's Ctrl-X. Without it a constant-power laser keeps
/// burning on the spot.
fn stop_bytes(choice: &ControllerChoice) -> &'static [u8] {
    match choice {
        ControllerChoice::Serial(serial) if serial.cutter.is_none() => SAFETY,
        ControllerChoice::Tcp(_) => SAFETY,
        ControllerChoice::Smoothie(_) => CTRL_X,
        _ => &[],
    }
}

impl Hub {
    /// The controller panicked: it is dropped, the job ends as after a lost link and the next
    /// try waits.
    pub(super) fn controller_failed(&self, inner: &mut Inner, now: Instant) {
        let controller = inner.controller.take();
        let _ = guarded(move || drop(controller));
        inner.pending_write.clear();
        inner.failure.panicked = false;
        inner.failure.close = Some(stop_bytes(&inner.failure.choice).to_vec());
        inner.failure.down = true;
        let wait = inner.failure.restarts.ended(self.at(now)).as_secs();
        let _ = inner.notices.send_at(
            LogLevel::Error,
            format!("{DETAIL}; trying again in {wait} s"),
        );
        Self::fail_read(inner);
        Self::publish_info(inner);
        let detail = DETAIL.to_owned();
        self.apply(
            inner,
            Event::ControllerLostWith { detail },
            now,
            &mut Vec::new(),
        );
    }

    /// Ends the wait after a failure when it is over: a controller that exists without a link is
    /// built again at once, the others when their link opens. No job resumes. False while the
    /// wait lasts.
    pub(super) fn revive(&self, inner: &mut Inner, now: Instant) -> bool {
        if !inner.failure.down {
            return true;
        }
        let at = self.at(now);
        if !inner.failure.restarts.may_start(at) {
            return false;
        }
        inner.failure.down = false;
        inner.failure.restarts.started(at);
        inner.controller = controller_of(&inner.failure.choice, &self.machine.path);
        if let Some(controller) = inner.controller.as_ref() {
            for event in controller.attach_events() {
                self.apply(inner, event, now, &mut Vec::new());
            }
            Self::publish_info(inner);
            self.apply(inner, Event::ControllerConnected, now, &mut Vec::new());
        }
        true
    }

    /// Whether the link thread may open its port now (not while a failed controller waits).
    pub(crate) fn may_open(&self, now: Instant) -> bool {
        let mut inner = self.lock();
        let may = self.revive(&mut inner, now);
        if may {
            // A stop that found no open port is not for the next one.
            inner.failure.close = None;
        }
        may
    }

    /// A turn of the controller's thread panicked outside the guarded controller calls: the
    /// controller has failed; the bytes to write before the port closes.
    pub(crate) fn thread_failed(&self, now: Instant) -> Vec<u8> {
        let mut inner = self.lock();
        if !inner.failure.down {
            self.controller_failed(&mut inner, now);
        }
        inner.failure.close.take().unwrap_or_default()
    }
}

#[cfg(test)]
pub(super) mod tests;
