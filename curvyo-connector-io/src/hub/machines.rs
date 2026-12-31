//! What a machine tells about itself (ADR r7rs, `specs/0177` MM5).

use std::sync::TryLockError;
use std::time::{Duration, Instant};

use curvyo_connector_core::log_chain::LogHead;
use curvyo_connector_core::{ControllerInfo, MachineId, MachineKind, MachineSummary, Message};

use super::{ControllerChoice, Hub, Inner, SmoothieLink};
use crate::connector::common::locked;

/// How long the list of machines waits for one of them.
const PATIENCE: Duration = Duration::from_millis(100);

/// The `[[machines]]` kind of a controller given by flags.
fn kind_of(choice: &ControllerChoice) -> &'static str {
    match choice {
        ControllerChoice::None => "",
        ControllerChoice::Fake(_) => "fake",
        ControllerChoice::Serial(serial) if serial.cutter.is_some() => "hpgl-serial",
        ControllerChoice::Serial(_) => "grbl-serial",
        ControllerChoice::Tcp(_) => "grbl-tcp",
        ControllerChoice::Usb(_) => "gpgl-usb",
        ControllerChoice::Linuxcnc(_) => "linuxcnc-rsh",
        ControllerChoice::Smoothie(s) => match s.link {
            SmoothieLink::Serial(_) => "smoothie-serial",
            SmoothieLink::Tcp(_) => "smoothie-tcp",
        },
        ControllerChoice::Duet(_) => "duet-http",
    }
}

impl Hub {
    /// The machine's id.
    #[must_use]
    pub fn machine_id(&self) -> MachineId {
        self.machine.id
    }

    /// Its name in the configuration, else the connector's.
    pub(crate) fn name(&self) -> String {
        let configured = self.lock().setup.as_ref().map(|m| m.name.clone());
        configured.unwrap_or_else(|| self.common.name())
    }

    /// Its entry of `Machines`. A machine whose lock does not come free in 100 ms is told as
    /// it was last: one that hangs must not hold up the list of the others.
    #[must_use]
    pub fn summary(&self) -> MachineSummary {
        let until = Instant::now() + PATIENCE;
        let inner = loop {
            match self.inner.try_lock() {
                Ok(inner) => break inner,
                Err(TryLockError::Poisoned(e)) => break e.into_inner(),
                Err(TryLockError::WouldBlock) => {}
            }
            if Instant::now() >= until
                && let Some(last) = locked(&self.last_summary).clone()
            {
                return last;
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        let summary = self.summary_of(&inner);
        *locked(&self.last_summary) = Some(summary.clone());
        summary
    }

    fn summary_of(&self, inner: &Inner) -> MachineSummary {
        if let Some(machine) = &inner.setup {
            let what = MachineKind::of_controller(&machine.controller);
            let kind = machine.controller.kind();
            return self.told(inner, machine.name.clone(), kind, what, machine.fixed);
        }
        let spindle = match &self.controller {
            ControllerChoice::Serial(serial) => serial.spindle,
            ControllerChoice::Tcp(tcp) => tcp.spindle,
            ControllerChoice::Fake(fake) => fake.spindle,
            _ => false,
        };
        let kind = kind_of(&self.controller);
        let what = MachineKind::of(kind, spindle);
        self.told(inner, self.common.name(), kind, what, false)
    }

    fn told(
        &self,
        inner: &Inner,
        name: String,
        kind: &str,
        what: MachineKind,
        fixed: bool,
    ) -> MachineSummary {
        let (state, job, alarm, detail) = match inner.machine.status() {
            Message::Status {
                state,
                job,
                alarm,
                detail,
                ..
            } => (state, job, alarm, detail),
            _ => (inner.machine.state(), None, None, None),
        };
        let waiting = match inner.machine.job_list() {
            Message::JobList { waiting, .. } => waiting.len(),
            _ => 0,
        };
        MachineSummary {
            id: self.machine.id,
            name,
            kind: kind.to_owned(),
            spindle: what == MachineKind::Mill,
            fixed,
            // Where it is plugged in is the owner's to read, by `GetConfig` (criterion 22).
            controller: inner
                .info
                .clone()
                .map(|info| ControllerInfo { port: None, ..info }),
            formats: Some(curvyo_connector_core::canonical::formats()),
            // Only a controller that laps announces the loop; another controller changes the
            // entry, so the next `Machines` tells it.
            frame: Some(curvyo_connector_core::FrameTakes::of(
                inner.controller.as_ref().is_some_and(|c| c.loops_frames()),
            )),
            jobs_head: self.log_head(),
            state,
            alarm,
            detail,
            job_name: job.is_some().then(|| inner.job_name.clone()),
            job,
            waiting: u32::try_from(waiting).unwrap_or(u32::MAX),
        }
    }

    /// Where its `jobs.log` ends; `None` before the first line.
    pub(crate) fn log_head(&self) -> Option<LogHead> {
        crate::chained_log::head(self.job_log.path()).ok().flatten()
    }

    /// `GetLog` of this machine's `jobs.log`: its last entries.
    #[must_use]
    pub fn log_lines(&self, last: u32) -> Vec<String> {
        crate::log_tail::entries(self.job_log.path(), last)
    }

    /// `GetLogSince` of this machine's `jobs.log`: the raw chained lines from `n` on.
    #[must_use]
    pub fn log_since(&self, n: u64) -> Vec<String> {
        crate::log_tail::since(self.job_log.path(), n)
    }
}
