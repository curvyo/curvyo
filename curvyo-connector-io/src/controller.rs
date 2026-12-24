//! The controller behind the job machine, as the hub drives it (`specs/0064-machine-connector/adrs.md`
//! C2): commands in, events, bytes for the port and terminal lines out. Pure: no port, clock or
//! thread; the caller passes the bytes read and the time since the server's start.

use std::time::Duration;

use curvyo_connector_core::{ControllerCommand, ControllerInfo, Event, Job};

/// What one turn of a controller produced.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Advance {
    /// Events for the job machine, in order.
    pub events: Vec<Event>,
    /// Bytes for the port, in order.
    pub write: Vec<u8>,
    /// Lines for the connector's terminal.
    pub notices: Vec<String>,
    /// The link is to be closed and opened again; the terminal line that says why.
    pub close: Option<String>,
}

/// A controller: the fake one or GRBL over serial.
pub trait Controller: Send {
    /// What it reports about itself; `None` until identified.
    fn info(&self) -> Option<ControllerInfo>;
    /// A command of the job machine (with the held job); events that follow at once. Bytes the
    /// command needs go out with the next [`Controller::advance`].
    fn command(
        &mut self,
        command: &ControllerCommand,
        job: Option<&Job>,
        at: Duration,
    ) -> Vec<Event>;
    /// Bytes read from the link since the last call, and the time since the server's start.
    fn advance(&mut self, read: &[u8], at: Duration) -> Advance;
    /// The add-ons whose markers the next job's stream holds for (ADR gy9m R5); only a GRBL
    /// link sees markers, every other controller ignores them.
    fn set_addons(&mut self, _ids: Vec<String>) {}
    /// The point rows locked at the connector, handed over before a Zero XY or Zero Z so the
    /// write of the active system can be refused (ADR sznq decision 3); only GRBL has points.
    fn set_locked_points(&mut self, _keys: Vec<curvyo_connector_core::PointKey>) {}
    /// The link to the controller opened (`true`) or was lost (`false`); only the controllers
    /// whose settings stand without a link (`LinuxCNC`, Smoothieware, Duet) keep themselves across
    /// it. The events end what was in flight when the link was lost.
    fn link(&mut self, _up: bool) -> Vec<Event> {
        Vec::new()
    }
    /// The name of a controller that takes Stop and settings only (`LinuxCNC`, S10a-C9); every
    /// motion message is refused with `NotForController`.
    fn stop_only(&self) -> Option<&'static str> {
        None
    }
    /// Whether the controller runs jobs (`LinuxCNC` from slice 1 of `specs/bkdk`) although it is
    /// a file source: its job messages and Pause, Resume and Stop are not refused (S1-C27).
    fn takes_jobs(&self) -> bool {
        false
    }
    /// The words a job message is refused with (`NotForController`) while the controller takes
    /// jobs but cannot run one here (a `LinuxCNC` connector that is not on its host).
    fn job_refusal(&self) -> Option<&'static str> {
        None
    }
    /// Why a start is refused before a byte is sent, from what the controller last reported
    /// (a `LinuxCNC` that is off or in E-stop, S1-C42); `at` is the time since the server's start.
    fn start_refusal(&self, _at: Duration) -> Option<(curvyo_connector_core::ErrorCode, String)> {
        None
    }
    /// A pin the controller's host reports outside its own link (`halcmd getp`) is wanted now.
    fn wants_pin(&self) -> bool {
        false
    }
    /// What the pin said (`None`: no answer); events that follow (the tool-change wait).
    fn sample_pin(&mut self, _value: Option<bool>) -> Vec<Event> {
        Vec::new()
    }
    /// What the running stream waits for from the hooks.
    fn addon_wait(&self) -> Option<crate::grbl::stream::AddonWait> {
        None
    }
    /// The awaited hook calls succeeded or were skipped: the stream goes on.
    fn addon_passed(&mut self) {}
}
